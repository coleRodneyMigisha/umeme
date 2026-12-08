// SPDX-License-Identifier: GPL-2.0
/*
 * umeme_ac: remember when the charger was plugged in or pulled out.
 * 
 * The kernel tells every registered "power supply notifier" whenever a power supply changes.
 * We register one, and when the change is on a Mains supply (a charger) we ask, in process context, whether it is online, and write a timestamped line into a small ring buffer.
 * Read the buffer with: cat /proc/umeme_events
 */

#include <linux/module.h>
#include <linux/power_supply.h>
#include <linux/proc_fs.h>
#include <linux/seq_file.h>
#include <linux/spinlock.h>
#include <linux/timekeeping.h>
#include <linux/workqueue.h>

#define MAX_EVENTS 64

struct ac_event {
    time64_t when;  // seconds since 1970 (wall clock)
    int online;     // 1 = plugged in, 0 = unplugged
    char name[24];  // the supply's name, e.g. "AC"
};

static struct ac_event events[MAX_EVENTS];
static unsigned int next_slot;      // where the next event goes
static unsigned int stored;         // how many slots are filled (at most MAX_EVENTS)
static DEFINE_SPINLOCK(events_lock);

// The notifier may run where sleeping is not allowed, so the real work is deferred to here.
static char pending_name[24];
static DEFINE_SPINLOCK(pending_lock);

static void record_work_fn(struct work_struct *work)
{
    char name[24];
    struct power_supply *psy;
    union power_supply_propval val;
    unsigned long flags;
    int online = -1;

    spin_lock_irqsave(&pending_lock, flags);
    strscpy(name, pending_name, sizeof(name));
    spin_unlock_irqrestore(&pending_lock, flags);

    psy = power_supply_get_by_name(name);   // takes a reference: psy cannot vanish
    if (!psy)
        return;
    if (!power_supply_get_property(psy, POWER_SUPPLY_PROP_ONLINE, &val))
        online = val.intval;
    power_supply_put(psy);  // give the reference back
    if (online < 0)
        return;

    spin_lock_irqsave(&events_lock, flags);
    // the same state twice in a row is not a plug/unplug: skip it
    if (stored && events[(next_slot + MAX_EVENTS - 1) % MAX_EVENTS].online == online) {
        spin_unlock_irqrestore(&events_lock, flags);
        return;
    }
    events[next_slot].when = ktime_get_real_seconds();
    events[next_slot].online = online;
    strscpy(events[next_slot].name, name, sizeof(events[next_slot].name));
    next_slot = (next_slot + 1) % MAX_EVENTS;
    if (stored < MAX_EVENTS)
        stored++;
    spin_unlock_irqrestore(&events_lock, flags);
    pr_info("umeme_ac: %s %s\n", name, online ? "plugged in" : "unplugged");
}

static DECLARE_WORK(record_work, record_work_fn);

static int umeme_psy_notify(struct notifier_block *nb, unsigned long event, void *data)
{
    struct power_supply *psy = data;
    unsigned long flags;
    
    if (event != PSY_EVENT_PROP_CHANGED || psy->desc->type != POWER_SUPPLY_TYPE_MAINS)
        return NOTIFY_DONE;
    spin_lock_irqsave(&pending_lock, flags);
    strscpy(pending_name, psy->desc->name, sizeof(pending_name));
    spin_unlock_irqrestore(&pending_lock, flags);
    schedule_work(&record_work);                /* run record_work_fn soon, in process context */
    return NOTIFY_OK;
}

static struct notifier_block umeme_nb = {
    .notifier_call = umeme_psy_notify,
};

/* /proc/umeme_events: one line per event, oldest first: "<unix time> <name> <0|1>" */
static int events_show(struct seq_file *m, void *v)
{
    unsigned int i, first;
    unsigned long flags;

    /* seq_printf only writes into a buffer and never sleeps, so it is safe under a spinlock.
     * (Copying all events to a local array first would put 2.6 KB on the 16 KB kernel stack.) */
    spin_lock_irqsave(&events_lock, flags);
    first = (next_slot + MAX_EVENTS - stored) % MAX_EVENTS;
    for (i = 0; i < stored; i++) {
        const struct ac_event *e = &events[(first + i) % MAX_EVENTS];

        seq_printf(m, "%lld %s %d\n", (long long)e->when, e->name, e->online);
    }
    spin_unlock_irqrestore(&events_lock, flags);
    return 0;
}

static int events_open(struct inode *inode, struct file *file)
{
    return single_open(file, events_show, NULL);
}

static const struct proc_ops events_ops = {
    .proc_open = events_open,
    .proc_read = seq_read,
    .proc_lseek = seq_lseek,
    .proc_release = single_release,
};


static int __init umeme_ac_init(void)
{
    int err;

    if (!proc_create("umeme_events", 0444, NULL, &events_ops))
        return -ENOMEM;
    err = power_supply_reg_notifier(&umeme_nb);
    if (err) {
        remove_proc_entry("umeme_events", NULL);
        return err;
    }
    pr_info("umeme_ac: loaded, see /proc/umeme_events\n");
    return 0;
}

static void __exit umeme_ac_exit(void)
{
    power_supply_unreg_notifier(&umeme_nb);    /* no new events after this... */
    cancel_work_sync(&record_work);            /* ...and wait for one still running */
    remove_proc_entry("umeme_events", NULL);
    pr_info("umeme_ac: unloaded\n");
}

module_init(umeme_ac_init);
module_exit(umeme_ac_exit);
MODULE_LICENSE("GPL");
MODULE_AUTHOR("Cole Rodney Migisha");
MODULE_DESCRIPTION("Timestamp charger plug/unplug events for umeme");
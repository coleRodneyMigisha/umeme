//! the decision maker: given a new reading, which actions should run?
//! 
//! this file does no I/O at all, so it is easy to test.
//! each level fires once per discharge: after the charger is plugged in again, everything is re-armed


use crate::battery::{Reading, Status};
use crate::config::Config;


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// show a warning notification with the battery percentage.
    Warn(u8),
    /// run the save hooks.
    Save(u8),
    /// suspend the laptop.
    Suspend(u8)
}


#[derive(Debug, Clone, Default)]
pub struct Guard {
    warned: bool,
    saved: bool,
    suspended: bool
}

impl Guard {
    pub fn new() -> Guard {
        Guard::default()
    }

    /// the suspend command failed (for example, another program was blocking sleep): try again at the next reading.
    pub fn suspend_failed(&mut self) {
        self.suspended = false;
    }

    /// decide what to do about `r`. 
    /// returns the actions in order (warn before save before suspend)
    pub fn decide(&mut self, r: &Reading, cfg: &Config) -> Vec<Action> {
        // on the charger (or full / charging): nothing to do, and re-arm every level.
        if r.ac_online || r.status != Status::Discharging {
            *self = Guard::default();
            return Vec::new();
        }
        let mut actions = Vec::new();
        // check from the mildest level to the most serious.
        // if the battery fell past several levels at once (e.g. umeme started at 4%), all of them fire, in order.
        if r.capacity <= cfg.warn_percent && !self.warned {
            self.warned = true;
            actions.push(Action::Warn(r.capacity));
        }
        if r.capacity <= cfg.save_percent && !self.saved {
            self.saved = true;
            actions.push(Action::Save(r.capacity));
        }
        if r.capacity <= cfg.suspend_percent && !self.suspended {
            self.suspended = true;
            actions.push(Action::Suspend(r.capacity));
        }
        actions
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn on_battery(capacity: u8) -> Reading {
        Reading {
            capacity,
            status: Status::Discharging,
            ac_online: false,
            now: None,
            rate: None
        }
    }

    fn charging(capacity: u8) -> Reading {
        Reading {
            capacity,
            status: Status::Charging,
            ac_online: true,
            now: None,
            rate: None
        }
    }

    #[test]
    fn each_level_fires_once() {
        let (mut g, cfg) = (Guard::new(), Config::default());
        assert_eq!(g.decide(&on_battery(50), &cfg), vec![]);
        assert_eq!(g.decide(&on_battery(20), &cfg), vec![Action::Warn(20)]);
        assert_eq!(g.decide(&on_battery(19), &cfg), vec![]); // already warned
        assert_eq!(g.decide(&on_battery(10), &cfg), vec![Action::Save(10)]);
        assert_eq!(g.decide(&on_battery(5), &cfg), vec![Action::Suspend(5)]);
        assert_eq!(g.decide(&on_battery(4), &cfg), vec![]);
    }

    #[test]
    fn charger_rearms_everything() {
        let (mut g, cfg) = (Guard::new(), Config::default());
        g.decide(&on_battery(15), &cfg);
        assert_eq!(g.decide(&charging(16), &cfg), vec![]);
        assert_eq!(g.decide(&on_battery(18), &cfg), vec![Action::Warn(18)]);
    }

    #[test]
    fn falling_past_several_levels_fires_all_in_order() {
        let (mut g, cfg) = (Guard::new(), Config::default());
        assert_eq!(
            g.decide(&on_battery(4), &cfg), vec![Action::Warn(4), Action::Save(4), Action::Suspend(4)]
        );
    }
}
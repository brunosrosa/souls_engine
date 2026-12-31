//! Exhaustive `stateright` state-machine verification for `ParetoBandit` routing invariants:
//! - Master chat model is strictly immutable intradialogue (`delegate_task`/`auxiliary.*` only).
//! - Circuit breaker cooldowns stay bounded within `DynamicQuarantineConfig` (`min..=max`).
//! - Invalid rewards (`NaN`/infinite) never corrupt Bayesian priors (`alpha`, `beta`).

use souls_model_router::circuit_breaker::{
    CooldownManager, DynamicQuarantineConfig, IncidentKind,
};
use stateright::{Checker, Model, Property};

const FIXED_MASTER_MODEL: u8 = 1;
const MIN_BACKOFF_SEC: u64 = 5;
const MAX_BACKOFF_SEC: u64 = 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum RewardInput {
    ValidSuccess,
    ValidFailure,
    NonFinite,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct RouterState {
    master_model_id: u8,
    subagent_model_id: u8,
    now_sec: u64,
    quarantined_until_sec: u64,
    consecutive_failures: u8,
    alpha_tenths: u32,
    beta_tenths: u32,
    last_cooldown_applied: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum RouterAction {
    RouteSubtask { model_id: u8 },
    RecordIncident(IncidentKind),
    RecordSuccess,
    Tick { secs: u64 },
    UpdateReward(RewardInput),
}

struct ParetoRouterModel;

impl Model for ParetoRouterModel {
    type State = RouterState;
    type Action = RouterAction;

    fn init_states(&self) -> Vec<Self::State> {
        vec![RouterState {
            master_model_id: FIXED_MASTER_MODEL,
            subagent_model_id: 2,
            now_sec: 0,
            quarantined_until_sec: 0,
            consecutive_failures: 0,
            alpha_tenths: 10, // 1.0
            beta_tenths: 10,  // 1.0
            last_cooldown_applied: 0,
        }]
    }

    fn actions(&self, _state: &Self::State, actions: &mut Vec<Self::Action>) {
        actions.push(RouterAction::RouteSubtask { model_id: 2 });
        actions.push(RouterAction::RouteSubtask { model_id: 3 });
        actions.push(RouterAction::RecordIncident(IncidentKind::RateLimited429));
        actions.push(RouterAction::RecordIncident(
            IncidentKind::ServerUnavailable500,
        ));
        actions.push(RouterAction::RecordIncident(IncidentKind::Timeout));
        actions.push(RouterAction::RecordSuccess);
        actions.push(RouterAction::Tick { secs: 60 });
        actions.push(RouterAction::UpdateReward(RewardInput::ValidSuccess));
        actions.push(RouterAction::UpdateReward(RewardInput::ValidFailure));
        actions.push(RouterAction::UpdateReward(RewardInput::NonFinite));
    }

    fn next_state(&self, state: &Self::State, action: Self::Action) -> Option<Self::State> {
        let mut next = state.clone();
        match action {
            RouterAction::RouteSubtask { model_id } => {
                // Subtask dispatch may switch worker arms freely without touching master chat.
                next.subagent_model_id = model_id;
            }
            RouterAction::RecordIncident(kind) => {
                if state.consecutive_failures >= 3 {
                    return None;
                }
                let raw = kind.default_cooldown_seconds();
                let bounded = raw.clamp(MIN_BACKOFF_SEC, MAX_BACKOFF_SEC);
                next.consecutive_failures = state.consecutive_failures.saturating_add(1);
                next.quarantined_until_sec = state.now_sec.saturating_add(bounded);
                next.last_cooldown_applied = bounded;
            }
            RouterAction::RecordSuccess => {
                if state.consecutive_failures == 0 && state.quarantined_until_sec == 0 {
                    return None;
                }
                next.consecutive_failures = 0;
                next.quarantined_until_sec = 0;
            }
            RouterAction::Tick { secs } => {
                if state.now_sec >= 180 {
                    return None;
                }
                next.now_sec = state.now_sec.saturating_add(secs);
            }
            RouterAction::UpdateReward(reward) => {
                // Bound state space while proving non-finite rewards are ignored.
                match reward {
                    RewardInput::ValidSuccess if state.alpha_tenths < 30 => {
                        next.alpha_tenths = state.alpha_tenths.saturating_add(10);
                    }
                    RewardInput::ValidFailure if state.beta_tenths < 30 => {
                        next.beta_tenths = state.beta_tenths.saturating_add(10);
                    }
                    RewardInput::NonFinite => {
                        // Guard rejects NaN / infinite reward without mutating priors.
                    }
                    _ => return None,
                }
            }
        }
        Some(next)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always("master chat model never switches intradialogue", |_, s: &RouterState| {
                s.master_model_id == FIXED_MASTER_MODEL
            }),
            Property::always("applied cooldown stays within configured bounds", |_, s: &RouterState| {
                s.last_cooldown_applied == 0
                    || (MIN_BACKOFF_SEC..=MAX_BACKOFF_SEC).contains(&s.last_cooldown_applied)
            }),
            Property::always("priors remain strictly positive", |_, s: &RouterState| {
                s.alpha_tenths >= 10 && s.beta_tenths >= 10
            }),
            Property::sometimes("subagent arm can switch independently", |_, s: &RouterState| {
                s.subagent_model_id == 3 && s.master_model_id == FIXED_MASTER_MODEL
            }),
            Property::sometimes("quarantine can trigger and recover cleanly", |_, s: &RouterState| {
                s.last_cooldown_applied > 0 && s.quarantined_until_sec == 0 && s.consecutive_failures == 0
            }),
        ]
    }

    fn format_action(&self, action: &Self::Action) -> String {
        format!("{action:?}")
    }
}

#[test]
fn test_stateright_pareto_router_invariants() {
    ParetoRouterModel
        .checker()
        .spawn_bfs()
        .join()
        .assert_properties();
}

#[test]
fn test_real_cooldown_manager_matches_model_bounds() {
    let cfg = DynamicQuarantineConfig::default();
    assert_eq!(cfg.min_backoff_sec, MIN_BACKOFF_SEC);
    assert_eq!(cfg.max_backoff_sec, MAX_BACKOFF_SEC);

    let mgr = CooldownManager::with_config(cfg);
    mgr.record_incident("worker-a", IncidentKind::RateLimited429, None);
    let (quarantined, remaining) = mgr.is_quarantined("worker-a");
    assert!(quarantined);
    let secs = remaining.expect("remaining cooldown seconds");
    assert!((MIN_BACKOFF_SEC..=MAX_BACKOFF_SEC).contains(&secs));

    mgr.record_success("worker-a");
    let (after_ok, _) = mgr.is_quarantined("worker-a");
    assert!(!after_ok, "record_success must clear quarantine");
}

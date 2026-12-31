//! Exhaustive `stateright` state-machine verification for GPU VRAM mutual exclusion
//! (`Tier 1` vs `Tier 2` under runtime-derived `vram_usable_mb` and thermal barrier).

use stateright::{Checker, Model, Property};

const THERMAL_BARRIER_C: u8 = 78;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum LoadedTier {
    Tier1Master,
    Tier2Subagent,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct VramState {
    tier1_loaded: bool,
    tier2_loaded: bool,
    vram_used_mb: u32,
    vram_usable_mb: u32,
    temperature_c: u8,
    last_load_accepted_hot: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum VramAction {
    RequestLoad { tier: LoadedTier, cost_mb: u32 },
    Unload,
    TempRise,
    TempCool,
}

struct VramMutualExclusionModel {
    usable_mb: u32,
}

impl Model for VramMutualExclusionModel {
    type State = VramState;
    type Action = VramAction;

    fn init_states(&self) -> Vec<Self::State> {
        vec![VramState {
            tier1_loaded: false,
            tier2_loaded: false,
            vram_used_mb: 0,
            vram_usable_mb: self.usable_mb,
            temperature_c: 55,
            last_load_accepted_hot: false,
        }]
    }

    fn actions(&self, _state: &Self::State, actions: &mut Vec<Self::Action>) {
        actions.push(VramAction::RequestLoad {
            tier: LoadedTier::Tier1Master,
            cost_mb: 3_200,
        });
        actions.push(VramAction::RequestLoad {
            tier: LoadedTier::Tier2Subagent,
            cost_mb: 2_800,
        });
        // Oversized candidate must always be refused (never spill to PCIe).
        actions.push(VramAction::RequestLoad {
            tier: LoadedTier::Tier1Master,
            cost_mb: self.usable_mb.saturating_add(512),
        });
        actions.push(VramAction::Unload);
        actions.push(VramAction::TempRise);
        actions.push(VramAction::TempCool);
    }

    fn next_state(&self, state: &Self::State, action: Self::Action) -> Option<Self::State> {
        let mut next = state.clone();
        next.last_load_accepted_hot = false;

        match action {
            VramAction::RequestLoad { tier, cost_mb } => {
                // Fail-closed thermal barrier & runtime usable VRAM gate.
                if state.temperature_c >= THERMAL_BARRIER_C || cost_mb > state.vram_usable_mb {
                    return None;
                }
                // Enforce mutual exclusion: unload active tier before loading the requested one.
                next.tier1_loaded = matches!(tier, LoadedTier::Tier1Master);
                next.tier2_loaded = matches!(tier, LoadedTier::Tier2Subagent);
                next.vram_used_mb = cost_mb;
                next.last_load_accepted_hot = state.temperature_c >= THERMAL_BARRIER_C;
            }
            VramAction::Unload => {
                next.tier1_loaded = false;
                next.tier2_loaded = false;
                next.vram_used_mb = 0;
            }
            VramAction::TempRise => {
                if state.temperature_c >= 85 {
                    return None;
                }
                next.temperature_c = state.temperature_c.saturating_add(15);
            }
            VramAction::TempCool => {
                if state.temperature_c <= 55 {
                    return None;
                }
                next.temperature_c = state.temperature_c.saturating_sub(15);
            }
        }

        Some(next)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always("tier1 and tier2 never coexist", |_, s: &VramState| {
                !(s.tier1_loaded && s.tier2_loaded)
            }),
            Property::always(
                "vram usage never exceeds runtime usable ceiling",
                |_, s: &VramState| s.vram_used_mb <= s.vram_usable_mb,
            ),
            Property::always(
                "no load accepted at or above thermal barrier",
                |_, s: &VramState| !s.last_load_accepted_hot,
            ),
            Property::sometimes("tier2 can load after unloading tier1", |_, s: &VramState| {
                s.tier2_loaded && !s.tier1_loaded
            }),
            Property::sometimes(
                "gpu can return to idle zero-vram state",
                |_, s: &VramState| !s.tier1_loaded && !s.tier2_loaded && s.vram_used_mb == 0,
            ),
        ]
    }

    fn format_action(&self, action: &Self::Action) -> String {
        format!("{action:?}")
    }
}

#[test]
fn test_stateright_vram_mutual_exclusion_holds_across_hardware_scales() {
    for usable_mb in [4_096u32, 5_294u32, 11_000u32] {
        VramMutualExclusionModel { usable_mb }
            .checker()
            .spawn_bfs()
            .join()
            .assert_properties();
    }
}

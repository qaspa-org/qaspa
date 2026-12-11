#![no_main]

use arbitrary::{Arbitrary, Unstructured};
use kaspa_mldsa::MlDsaLevel;
use kaspa_wallet_keys::keypair_mldsa::MlDsaKeypair;
use libfuzzer_sys::fuzz_target;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Status {
    #[default]
    Inactive,
    Active,
    Revoked,
}

#[derive(Debug, Clone, Copy)]
enum Command {
    Create(u8),
    Rotate,
    Revoke,
    AttachStealth(u64),
    DetachStealth(u64),
    Unlock,
    Lock,
}

impl Arbitrary<'_> for Command {
    fn arbitrary(u: &mut Unstructured<'_>) -> arbitrary::Result<Self> {
        let tag = u.int_in_range::<u8>(0..=6)?;
        Ok(match tag {
            0 => Command::Create(u.arbitrary()?),
            1 => Command::Rotate,
            2 => Command::Revoke,
            3 => Command::AttachStealth(u.arbitrary()?),
            4 => Command::DetachStealth(u.arbitrary()?),
            5 => Command::Unlock,
            _ => Command::Lock,
        })
    }
}

#[derive(Default)]
struct MasterMachine {
    status: Status,
    anchor: Option<[u8; 32]>,
    level: Option<MlDsaLevel>,
    locked: bool,
    rotations: u64,
    stealth_links: HashMap<u64, [u8; 32]>,
}

impl MasterMachine {
    fn choose_level(seed: u8) -> MlDsaLevel {
        match seed % 3 {
            0 => MlDsaLevel::Level2,
            1 => MlDsaLevel::Level3,
            _ => MlDsaLevel::Level5,
        }
    }

    fn new_anchor(level: MlDsaLevel) -> [u8; 32] {
        let pair = MlDsaKeypair::random(level).unwrap();
        *pair.anchor().as_bytes()
    }

    fn apply(&mut self, cmd: Command) {
        let before_anchor = self.anchor;
        let before_status = self.status;
        let before_links = self.stealth_links.clone();

        match cmd {
            Command::Create(seed) => {
                // Cannot create a new master if already revoked
                if self.status == Status::Revoked {
                    return;
                }
                let level = Self::choose_level(seed);
                self.anchor = Some(Self::new_anchor(level));
                self.level = Some(level);
                self.status = Status::Active;
                self.locked = false;
                self.rotations = 0;
                // Existing stealth accounts remain bound to the anchor they were
                // originally linked to; creating a new master must not rewrite them.
            }
            Command::Rotate => {
                if self.status == Status::Revoked {
                    return;
                }
                if let Some(level) = self.level {
                    let mut candidate = Self::new_anchor(level);
                    if Some(candidate) == self.anchor {
                        candidate = Self::new_anchor(level);
                    }
                    self.anchor = Some(candidate);
                    self.status = Status::Active;
                    self.locked = false;
                    self.rotations = self.rotations.saturating_add(1);
                }
            }
            Command::Revoke => {
                if self.anchor.is_some() {
                    self.status = Status::Revoked;
                    self.locked = true;
                }
            }
            Command::AttachStealth(id) => {
                if let Some(anchor) = self.anchor {
                    match self.stealth_links.get(&id) {
                        Some(existing) if existing != &anchor => {
                            // Production rejects re-linking an existing stealth
                            // account to a different master; model that as a no-op.
                        }
                        Some(_) => {} // Idempotent link to the same master.
                        None => {
                            self.stealth_links.insert(id, anchor);
                        }
                    }
                }
            }
            Command::DetachStealth(id) => {
                self.stealth_links.remove(&id);
            }
            Command::Unlock => {
                if self.status != Status::Revoked {
                    self.locked = false;
                }
            }
            Command::Lock => {
                self.locked = true;
            }
        }

        // Invariants
        if self.status == Status::Revoked {
            assert!(self.locked, "revoked state must remain locked");
        }
        if before_status == Status::Revoked {
            assert_eq!(before_anchor, self.anchor, "revoked anchor cannot change");
        }
        if self.anchor != before_anchor {
            assert!(
                matches!(cmd, Command::Rotate | Command::Create(_)),
                "anchor changes only on create/rotate"
            );
        }
        if matches!(cmd, Command::Rotate) && before_anchor.is_some() {
            assert_ne!(before_anchor, self.anchor, "rotate must change anchor");
        }
        // Rotation changes the active master, not the immutable master binding
        // stored on previously linked stealth accounts. A link may therefore
        // legitimately refer to an older anchor. Existing links must never be
        // silently rewritten by unrelated state transitions.
        for (id, old_anchor) in before_links {
            if matches!(cmd, Command::DetachStealth(detached) if detached == id) {
                assert!(!self.stealth_links.contains_key(&id), "explicitly detached stealth link must be removed");
            } else {
                assert_eq!(
                    self.stealth_links.get(&id),
                    Some(&old_anchor),
                    "stealth master binding must remain present and immutable"
                );
            }
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let mut u = Unstructured::new(data);
    if let Ok(mut commands) = Vec::<Command>::arbitrary(&mut u) {
        commands.truncate(64);
        let mut machine = MasterMachine::default();
        for cmd in commands {
            machine.apply(cmd);
        }
    }
});

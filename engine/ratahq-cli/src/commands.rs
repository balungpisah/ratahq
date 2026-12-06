//! Offline command names, accepted value flags and accepted switches (flags without a value);
//! handlers retain validation order.

macro_rules! commands {
    ($($($variant:ident => $name:literal)|+ [$($flag:literal),* $(,)?] $({$($switch:literal),* $(,)?})?),+ $(,)?) => {
        #[derive(Clone, Copy, Eq, PartialEq)]
        pub(super) enum Command {
            $($($variant,)+)+
        }

        impl Command {
            pub(super) fn parse(name: &str) -> Option<Self> {
                match name {
                    $($($name => Some(Self::$variant),)+)+
                    _ => None,
                }
            }

            pub(super) fn flags(self) -> &'static [&'static str] {
                match self {
                    $($(Self::$variant)|+ => &[$($flag),*],)+
                }
            }

            pub(super) fn switches(self) -> &'static [&'static str] {
                match self {
                    $($(Self::$variant)|+ => &[$($($switch),*)?],)+
                }
            }
        }
    };
}

commands! {
    Help => "help" [],
    RosterDispositions => "roster-dispositions" ["roster", "subjects"],
    Manifest => "manifest" ["snapshot", "roster"],
    Attribute => "attribute" | Scores => "scores" ["artifact", "manifest"],
    Revoke => "revoke" ["snapshot", "subject"],
    Residue => "residue" ["artifact", "group"],
    VerifyManifest => "verify-manifest" ["manifest"],
    Trust => "trust" ["input"] {"exact", "explain"},
    TrustHealth => "trust-health" ["input"],
    TrustSimulate => "trust-simulate" ["params"],
    TrustShadowDiff => "trust-shadow-diff" ["input", "proposal"],
}

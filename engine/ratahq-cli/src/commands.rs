//! Offline command names and accepted flags; handlers retain validation order.

macro_rules! commands {
    ($($($variant:ident => $name:literal)|+ [$($flag:literal),* $(,)?]),+ $(,)?) => {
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
}

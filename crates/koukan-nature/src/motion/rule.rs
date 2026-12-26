//! Rules applied in order ([`Rule`]) and their sequence ([`Seq`]). The parts change a shared
//! context in a fixed order, and an earlier part can stop the rest (for example, a startled fish
//! ignores everything else). Use this where the order decides the result, and [`super::mind::All`]
//! where urges add up.

/// Whether to go on to the next rule after one is applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Go,
    Stop,
}

/// A rule that acts on the context `C`.
pub trait Rule<C: ?Sized> {
    fn apply(&self, c: &mut C) -> Flow;
}

/// Applies rules in the order given, and stops at the first that returns [`Flow::Stop`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Seq<T>(pub T);

macro_rules! seq {
    ($($t:ident $i:tt),+) => {
        impl<C: ?Sized, $($t: Rule<C>),+> Rule<C> for Seq<($($t,)+)> {
            fn apply(&self, c: &mut C) -> Flow {
                $(
                    if self.0.$i.apply(c) == Flow::Stop {
                        return Flow::Stop;
                    }
                )+
                Flow::Go
            }
        }
    };
}
seq!(A 0);
seq!(A 0, B 1);
seq!(A 0, B 1, D 2);
seq!(A 0, B 1, D 2, E 3);
seq!(A 0, B 1, D 2, E 3, F 4);
seq!(A 0, B 1, D 2, E 3, F 4, G 5);
seq!(A 0, B 1, D 2, E 3, F 4, G 5, H 6);
seq!(A 0, B 1, D 2, E 3, F 4, G 5, H 6, I 7);
seq!(A 0, B 1, D 2, E 3, F 4, G 5, H 6, I 7, J 8);
seq!(A 0, B 1, D 2, E 3, F 4, G 5, H 6, I 7, J 8, K 9);
seq!(A 0, B 1, D 2, E 3, F 4, G 5, H 6, I 7, J 8, K 9, L 10);
seq!(A 0, B 1, D 2, E 3, F 4, G 5, H 6, I 7, J 8, K 9, L 10, M 11);

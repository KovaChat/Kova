use std::{collections::HashMap, hash::Hash, path::PathBuf, sync::Arc, time::Instant};

use rustc_hash::FxHashMap;

pub trait FromCore<C>: Sized {
    fn from_core(value: C) -> Self;
}

pub trait IntoCore<C> {
    fn into_core(self) -> C;
}

macro_rules! same {
    ($($type:ty),*) => {
        $(
            impl FromCore<$type> for $type {
                fn from_core(value: $type) -> Self {
                    value
                }
            }

            impl IntoCore<$type> for $type {
                fn into_core(self) -> $type {
                    self
                }
            }
        )*
    };
}

same!(bool, u8, u16, u32, u64, i64, f32, f64, String);

impl FromCore<Arc<str>> for String {
    fn from_core(value: Arc<str>) -> Self {
        value.as_ref().into()
    }
}

impl FromCore<&'static str> for String {
    fn from_core(value: &'static str) -> Self {
        value.into()
    }
}

impl FromCore<PathBuf> for String {
    fn from_core(value: PathBuf) -> Self {
        value.to_string_lossy().into_owned()
    }
}

impl FromCore<usize> for u32 {
    fn from_core(value: usize) -> Self {
        Self::try_from(value).unwrap_or(Self::MAX)
    }
}

impl FromCore<Instant> for u64 {
    fn from_core(value: Instant) -> Self {
        value.elapsed().as_millis() as Self
    }
}

impl<T: FromCore<C>, C> FromCore<Option<C>> for Option<T> {
    fn from_core(value: Option<C>) -> Self {
        value.map(T::from_core)
    }
}

impl<T: FromCore<C>, C> FromCore<Vec<C>> for Vec<T> {
    fn from_core(value: Vec<C>) -> Self {
        value.into_iter().map(T::from_core).collect()
    }
}

impl<T: FromCore<C>, C: Clone> FromCore<Arc<[C]>> for Vec<T> {
    fn from_core(value: Arc<[C]>) -> Self {
        value.iter().cloned().map(T::from_core).collect()
    }
}

impl<T: FromCore<C>, C> FromCore<Box<C>> for T {
    fn from_core(value: Box<C>) -> Self {
        T::from_core(*value)
    }
}

impl<T: FromCore<C>, C: Clone> FromCore<Arc<C>> for T {
    fn from_core(value: Arc<C>) -> Self {
        T::from_core(Arc::unwrap_or_clone(value))
    }
}

impl<K: FromCore<A> + Eq + Hash, V: FromCore<B>, A, B> FromCore<FxHashMap<A, B>> for HashMap<K, V> {
    fn from_core(value: FxHashMap<A, B>) -> Self {
        value
            .into_iter()
            .map(|(key, value)| (K::from_core(key), V::from_core(value)))
            .collect()
    }
}

impl IntoCore<Arc<str>> for String {
    fn into_core(self) -> Arc<str> {
        self.into()
    }
}

impl IntoCore<PathBuf> for String {
    fn into_core(self) -> PathBuf {
        self.into()
    }
}

impl IntoCore<usize> for u32 {
    fn into_core(self) -> usize {
        self as usize
    }
}

impl<T: IntoCore<C>, C> IntoCore<Option<C>> for Option<T> {
    fn into_core(self) -> Option<C> {
        self.map(T::into_core)
    }
}

impl<T: IntoCore<C>, C> IntoCore<Vec<C>> for Vec<T> {
    fn into_core(self) -> Vec<C> {
        self.into_iter().map(T::into_core).collect()
    }
}

impl<T: IntoCore<C>, C> IntoCore<Arc<[C]>> for Vec<T> {
    fn into_core(self) -> Arc<[C]> {
        self.into_iter().map(T::into_core).collect()
    }
}

impl<T: IntoCore<C>, C> IntoCore<Box<C>> for T {
    fn into_core(self) -> Box<C> {
        Box::new(self.into_core())
    }
}

impl<T: IntoCore<C>, C> IntoCore<Arc<C>> for T {
    fn into_core(self) -> Arc<C> {
        Arc::new(self.into_core())
    }
}

impl<K: IntoCore<A>, V: IntoCore<B>, A: Eq + Hash, B> IntoCore<FxHashMap<A, B>> for HashMap<K, V> {
    fn into_core(self) -> FxHashMap<A, B> {
        self.into_iter()
            .map(|(key, value)| (key.into_core(), value.into_core()))
            .collect()
    }
}

macro_rules! record {
    (out $name:ident { $($field:ident: $type:ty,)* }) => {
        record!(@define $name { $($field: $type,)* });
        record!(@out $name { $($field,)* });
    };
    (in $name:ident { $($field:ident: $type:ty,)* }) => {
        record!(@define $name { $($field: $type,)* });
        record!(@in $name { $($field,)* });
    };
    (both $name:ident { $($field:ident: $type:ty,)* }) => {
        record!(@define $name { $($field: $type,)* });
        record!(@out $name { $($field,)* });
        record!(@in $name { $($field,)* });
    };
    (@define $name:ident { $($field:ident: $type:ty,)* }) => {
        #[derive(uniffi::Record)]
        pub struct $name {
            $(pub $field: $type,)*
        }
    };
    (@out $name:ident { $($field:ident,)* }) => {
        impl crate::cross::FromCore<kova_core::$name> for $name {
            fn from_core(value: kova_core::$name) -> Self {
                Self {
                    $($field: crate::cross::FromCore::from_core(value.$field),)*
                }
            }
        }
    };
    (@in $name:ident { $($field:ident,)* }) => {
        impl crate::cross::IntoCore<kova_core::$name> for $name {
            fn into_core(self) -> kova_core::$name {
                kova_core::$name {
                    $($field: crate::cross::IntoCore::into_core(self.$field),)*
                }
            }
        }
    };
}

macro_rules! choice {
    (out $name:ident $body:tt) => {
        choice!(@define $name $body);
        choice!(@out $name $body);
    };
    (in $name:ident $body:tt) => {
        choice!(@define $name $body);
        choice!(@in $name $body);
    };
    (both $name:ident $body:tt) => {
        choice!(@define $name $body);
        choice!(@out $name $body);
        choice!(@in $name $body);
    };
    (@define $name:ident { $($variant:ident $(($($item:ident: $item_type:ty),+))? $({ $($field:ident: $type:ty),+ })?,)* }) => {
        #[allow(clippy::large_enum_variant)]
        #[derive(uniffi::Enum)]
        pub enum $name {
            $($variant $({ $($item: $item_type),+ })? $({ $($field: $type),+ })?,)*
        }
    };
    (@out $name:ident { $($variant:ident $(($($item:ident: $item_type:ty),+))? $({ $($field:ident: $type:ty),+ })?,)* }) => {
        impl crate::cross::FromCore<kova_core::$name> for $name {
            fn from_core(value: kova_core::$name) -> Self {
                match value {
                    $(kova_core::$name::$variant $(($($item),+))? $({ $($field),+ })? => Self::$variant
                        $({ $($item: crate::cross::FromCore::from_core($item)),+ })?
                        $({ $($field: crate::cross::FromCore::from_core($field)),+ })?,)*
                }
            }
        }
    };
    (@in $name:ident { $($variant:ident $(($($item:ident: $item_type:ty),+))? $({ $($field:ident: $type:ty),+ })?,)* }) => {
        impl crate::cross::IntoCore<kova_core::$name> for $name {
            fn into_core(self) -> kova_core::$name {
                match self {
                    $(Self::$variant $({ $($item),+ })? $({ $($field),+ })? => kova_core::$name::$variant
                        $(($(crate::cross::IntoCore::into_core($item)),+))?
                        $({ $($field: crate::cross::IntoCore::into_core($field)),+ })?,)*
                }
            }
        }
    };
}

use std::{
    any::{Any, TypeId},
    collections::HashMap,
};

use crate::session::Session;

/// What each area keeps in the session, one value of each type.
#[derive(Default)]
pub struct AreaStates(HashMap<TypeId, Box<dyn Any>>);

impl Session {
    /// `None` until somebody changed it.
    pub fn area<T: 'static>(&self) -> Option<&T> {
        self.areas.0.get(&TypeId::of::<T>())?.downcast_ref()
    }

    pub fn area_mut<T: Default + 'static>(&mut self) -> &mut T {
        let known = self.areas.0.entry(TypeId::of::<T>());
        known
            .or_insert_with(|| Box::new(T::default()))
            .downcast_mut()
            .expect("the key is the type of the value")
    }
}

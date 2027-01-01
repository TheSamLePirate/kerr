//! Pas encore d'encodeur ici : sous Windows, Media Foundation viendra ensuite.

use std::path::Path;
use std::time::Duration;

use crate::{Format, Pose};

pub fn place_libre(_: &Path) -> Option<u64> {
    None
}

pub enum Ecrivain {}

impl Ecrivain {
    pub fn ouvrir(_: &Path, _: Format) -> Result<Self, String> {
        Err("Filmer n'est pas encore possible sur ce système".into())
    }
    pub fn poser(&mut self, _: &[u8], _: usize, _: Duration) -> Result<Pose, String> {
        match *self {}
    }
    pub fn poser_son(&mut self, _: &[f32], _: u64) -> Result<Pose, String> {
        match *self {}
    }
    pub fn finir(self, _: Duration) -> Result<(), String> {
        match self {}
    }
}

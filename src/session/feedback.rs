//! Bridge the 500 Hz contact solver to the display and device clocks.
use frottle_flight::{ContactMaterial, Quad, STEP};
use frottle_workers::{ContactSound, Finish};

#[derive(Default)]
pub(super) struct Feedback {
    pub generation: u32,
    pub touch: f32,
    pub rub: f32,
    pub sound: ContactSound,
    pub flow: [f32; 2],
    hold: f32,
}

impl Feedback {
    pub(super) fn reset(&mut self) {
        let strike = self.sound.strike;
        let next = self.generation.wrapping_add(1);
        *self = Self::default();
        self.generation = next;
        self.sound.strike = strike;
    }

    pub(super) fn step(&mut self, quad: &Quad) {
        let dt = STEP.as_secs_f32();
        // Keep short loads long enough for the next USB pulse, without
        // relaxing the separate sustained wind audio threshold.
        for (level, load) in self.flow.iter_mut().zip(quad.airflow()) {
            let time = if load > *level { 0.016 } else { 0.078 };
            *level += dt / time * (load - *level);
        }
        if quad.crashed() {
            self.flow = [0.; 2];
        }

        let contact = quad.surface_contact();
        let sound = &mut self.sound;
        self.hold -= dt;
        if self.hold <= 0. {
            sound.normal_mps = 0.;
        }
        // Filter out gravity's tiny support impulses on a stationary quad.
        // A harder second hit may replace a light touch even in the hold.
        if contact.normal_mps >= 0.22 && contact.normal_mps > sound.normal_mps * 1.3 {
            self.hold = 0.08;
            sound.strike = sound.strike.wrapping_add(1).max(1);
            sound.normal_mps = contact.normal_mps;
            self.touch = self.touch.max(contact.normal_mps);
        }
        self.touch = self.touch.max(quad.water_impact_mps());

        // Bridge the gaps between intermittent contacts over the skin.
        let slip = ((contact.slide_mps - 0.35) / 14.).clamp(0., 1.).sqrt();
        let pressure = (contact.normal_mps / 0.055).clamp(0., 1.);
        let friction = slip * pressure;
        // Bridge one USB polling interval, but let the audible scrape
        // fall away more quickly when contact breaks.
        self.rub = (self.rub * (1. - dt / 0.042)).max(friction);
        if self.rub < 0.001 {
            self.rub = 0.;
        }
        sound.friction = (sound.friction * (1. - dt / 0.021)).max(friction);
        if sound.friction < 0.001 {
            sound.friction = 0.;
        }
        if contact.normal_mps > 0. && (self.hold <= 0. || contact.normal_mps >= sound.normal_mps) {
            sound.finish = match contact.material {
                ContactMaterial::Hard => Finish::Hard,
                ContactMaterial::Metal => Finish::Metal,
                ContactMaterial::Wood => Finish::Wood,
                ContactMaterial::Glass => Finish::Glass,
                ContactMaterial::Soft => Finish::Soft,
            };
        }
    }
}

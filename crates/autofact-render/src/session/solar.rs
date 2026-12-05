//! Session: solar responsibility.
use super::*;

impl Session {
    /// Calcula `(night_factor, twilight_factor, solar_hours, sun_dir)` para el reloj planetario actual.
    pub fn solar_state(&self) -> (f32, f32, f32, [f32; 3]) {
        #[inline]
        fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
            let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        }

        match self.solar_mode {
            SolarMode::FixedDay => (0.0, 0.0, 12.5, [0.38, 0.52, 0.765]),
            SolarMode::FixedNight => (1.0, 0.0, 0.0, [-0.42, 0.48, 0.76]),
            SolarMode::AutoCycle => {
                let ph = self.solar_phase.rem_euclid(1.0);
                let hours = ph * 24.0;
                // Amanecer: 05:30..07:45 · Día industrial largo: 07:45..18:00 · Atardecer: 18:00..20:15 · Noche: 20:15..05:30
                let day_rise = smoothstep(5.5, 7.6, hours);
                let day_fall = 1.0 - smoothstep(18.1, 20.3, hours);
                let daylight = (day_rise * day_fall).clamp(0.0, 1.0);
                let night = 1.0 - daylight;

                let dawn_bell = smoothstep(5.2, 6.6, hours) * (1.0 - smoothstep(6.6, 8.2, hours));
                let dusk_bell =
                    smoothstep(17.2, 18.7, hours) * (1.0 - smoothstep(18.7, 20.4, hours));
                let twilight = (dawn_bell + dusk_bell).clamp(0.0, 1.0);

                // Arco solar suave Este (+X) -> Mediodía Sur (+Y/+Z) -> Oeste (-X)
                let day_u = ((hours - 5.8) / 14.2).clamp(0.0, 1.0);
                let sun_ang = (0.5 - day_u) * 2.05; // +1.02 rad (Este) -> 0 (Sur) -> -1.02 rad (Oeste)
                let sx = sun_ang.sin() * 0.74;
                let sy = 0.44 + 0.14 * sun_ang.cos();
                let sz = (0.36 + 0.50 * (day_u * std::f32::consts::PI).sin().max(0.0)).max(0.36);
                (night, twilight, hours, [sx, sy, sz])
            }
        }
    }

    /// Alterna `AutoCycle -> FixedDay -> FixedNight -> AutoCycle` (`L` o botón de reloj solar).
    pub fn cycle_solar_mode(&mut self) {
        self.solar_mode = self.solar_mode.next();
        let (night, _, hours, _) = self.solar_state();
        self.night_mode = night > 0.45;
        let hh = (hours.floor() as u32) % 24;
        let mm = ((hours.fract() * 60.0).floor() as u32) % 60;
        let msg = match self.solar_mode {
            SolarMode::AutoCycle => format!(
                "Ciclo Solar AUTO ({:02}:{:02}) · Amanecer, día industrial, atardecer y noche",
                hh, mm
            ),
            SolarMode::FixedDay => {
                "Sol Fijo · Mediodía industrial (12:30) de máximo contraste".to_string()
            }
            SolarMode::FixedNight => {
                "Noche Fija · Oscuridad estilo Factorio con linterna frontal activa".to_string()
            }
        };
        self.emit_sfx(6);
        self.set_status(msg);
    }
}

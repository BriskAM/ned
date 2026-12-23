//! The forces of a link graph: dots push each other apart like magnets, links
//! pull like springs, and each dot falls to the middle, harder the more links
//! it has. It cools as it goes, so it always comes to rest.

/// Below this the picture is still.
const COLD: f32 = 0.02;
/// How long a link likes to be.
const LINK: f32 = 105.;

#[derive(Debug, Clone, Default)]
pub struct Force {
    pub at: Vec<(f32, f32)>,
    speed: Vec<(f32, f32)>,
    links: Vec<usize>,
    edges: Vec<(usize, usize)>,
    heat: f32,
}

/// The radius of a dot with this many links.
pub fn radius(links: usize) -> f32 {
    3. + (links as f32).sqrt() * 0.85
}

impl Force {
    pub fn new(at: Vec<(f32, f32)>, edges: Vec<(usize, usize)>) -> Force {
        let mut links = vec![0; at.len()];
        for &(a, b) in &edges {
            links[a] += 1;
            links[b] += 1;
        }
        Force { speed: vec![(0., 0.); at.len()], at, links, edges, heat: 1. }
    }

    pub fn links(&self, i: usize) -> usize {
        self.links[i]
    }

    pub fn moving(&self) -> bool {
        self.heat > COLD
    }

    /// Wakes the graph, such as when a dot is pulled.
    pub fn warm(&mut self) {
        self.heat = self.heat.max(0.35);
    }

    /// One step. The `held` dot stays where the pointer put it.
    pub fn step(&mut self, held: Option<usize>) {
        let n = self.at.len();
        let mut push = vec![(0f32, 0f32); n];
        for a in 0..n {
            for b in a + 1..n {
                let (mut dx, mut dy) = (self.at[a].0 - self.at[b].0, self.at[a].1 - self.at[b].1);
                if dx == 0. && dy == 0. {
                    (dx, dy) = (0.1 * (a + 1) as f32, 0.1);
                }
                let d = (dx * dx + dy * dy).sqrt().max(1.);
                // Magnets, stronger between busy dots, and a hard wall close by.
                let mass = (1. + 0.15 * self.links[a] as f32) * (1. + 0.15 * self.links[b] as f32);
                let room = radius(self.links[a]) + radius(self.links[b]) + 34.;
                let force = (4200. * mass / (d * d)).min(14.) + (room - d).max(0.) * 0.35;
                let (x, y) = (dx / d * force, dy / d * force);
                push[a] = (push[a].0 + x, push[a].1 + y);
                push[b] = (push[b].0 - x, push[b].1 - y);
            }
        }
        for &(a, b) in &self.edges {
            let (dx, dy) = (self.at[b].0 - self.at[a].0, self.at[b].1 - self.at[a].1);
            let d = (dx * dx + dy * dy).sqrt().max(1.);
            // A dot with many links is not torn apart by all of them at once.
            let stiff = 0.08 / (self.links[a].min(self.links[b]).max(1) as f32).sqrt();
            let force = (d - LINK) * stiff;
            let (x, y) = (dx / d * force, dy / d * force);
            push[a] = (push[a].0 + x, push[a].1 + y);
            push[b] = (push[b].0 - x, push[b].1 - y);
        }
        for i in 0..n {
            let fall = 0.007 * (1. + 0.35 * self.links[i] as f32).min(4.);
            let force = (push[i].0 - self.at[i].0 * fall, push[i].1 - self.at[i].1 * fall);
            if held == Some(i) {
                self.speed[i] = (0., 0.);
                continue;
            }
            let mut speed = ((self.speed[i].0 + force.0 * self.heat) * 0.7, (self.speed[i].1 + force.1 * self.heat) * 0.7);
            let fast = (speed.0 * speed.0 + speed.1 * speed.1).sqrt();
            if fast > 12. {
                speed = (speed.0 * 12. / fast, speed.1 * 12. / fast);
            }
            self.speed[i] = speed;
            self.at[i] = (self.at[i].0 + speed.0, self.at[i].1 + speed.1);
        }
        self.heat *= 0.985;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apart(f: &Force, a: usize, b: usize) -> f32 {
        ((f.at[a].0 - f.at[b].0).powi(2) + (f.at[a].1 - f.at[b].1).powi(2)).sqrt()
    }

    #[test]
    fn dots_keep_apart_the_busy_one_takes_the_middle_and_all_comes_to_rest() {
        // A hub with four leaves, and one dot on its own, all started close.
        let start = (0..6).map(|i| (i as f32, (i * i) as f32 * 0.5)).collect();
        let mut force = Force::new(start, vec![(0, 1), (0, 2), (0, 3), (0, 4)]);
        let mut steps = 0;
        while force.moving() {
            force.step(None);
            steps += 1;
        }
        assert!(steps < 600);
        for a in 0..6 {
            for b in a + 1..6 {
                assert!(apart(&force, a, b) > 25., "{a} and {b} are too close");
            }
        }
        let far = |i: usize| (force.at[i].0.powi(2) + force.at[i].1.powi(2)).sqrt();
        assert!((1..6).all(|i| far(0) < far(i)), "the hub is the closest to the middle");
    }

    #[test]
    fn a_held_dot_stays() {
        let mut force = Force::new(vec![(0., 0.), (5., 0.)], vec![(0, 1)]);
        force.step(Some(0));
        assert_eq!(force.at[0], (0., 0.));
        assert!(force.at[1].0 > 5.);
    }
}

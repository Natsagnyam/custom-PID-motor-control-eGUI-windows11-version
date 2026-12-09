use eframe::egui;
use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, Vec2};
use egui_plot::{Line, Plot, PlotPoints};

const HISTORY_LEN: usize = 1024;
const RING_MASK: usize = HISTORY_LEN - 1;
const TICK_MSEC: u64 = 10; // Plot 1 & 2: 1 tick = 10 msec
const PLOT3_TICK_MSEC: u64 = 1; // Plot 3: 1 tick = 1 msec
const PLOT3_MAX_TICKS: u64 = 20; // 20 ticks: 0.000 sec -> 0.020 sec (0 -> 20 msec)
const EVAL_TICKS: usize = 260; // 2.60 sec evaluation horizon
const STEP_ON_TICK: u64 = 20; // Plot 2: 0% until 0.20 sec (20 ticks), then step to 100%
const PLOT2_MAX_TICKS: u64 = 250; // Plot 2: Hold capture at 2.50 sec (250 ticks)
const MAX_OUTPUT_PCT: i64 = 120; // Allow up to 20% overshoot (120% on 100% step)

const FAO_DOWNING_STREET_TEXT: &str = "\
Author 
Mr. Natsagnyam Namkhai (Natska)
British Mongolian Engineer
APO innovation champion for 2015
Mongolian President’s Knight, State Laureate
Mobile (MN): +976 9507 0287 — WhatsApp / Telegram / WeChat
Mobile (UK): +44 7510 268289 — Viber
Email: nanyam22@gmail.com
https://github.com/Natsagnyam/
Wikipedia page:
https://share.google/72CG3tW4LYa3BHBKu


FAO DOWNING STREET

Under the serene watch of bright angelic hosts, the lead-lag blocks shine as living AC gains. \
They sense the whisper of acceleration upon the wind, so no earthly sensor for speed or acceleration ever needs to be added. \
When motion flows at a steady speed, AC gain rests as pure as a single strand of electrical wire; \
when speed quickens or slows—true acceleration—the AC gain rises or falls of its own accord. \
In nature's true measure, AC gain is always less than 1 pu (100%), yet academics pushed it above 100%—and in that overreach, \
UK startups lost customer orders, as I witnessed firsthand in Britain under EU standards. \
May 10 Downing Street guard the realm from academic and EU-standard illusions, and restore once more the enduring classic British industrial standards.

Furthermore, this academic distortion—this UK academic overreach—damages the following areas:
- Incorrect PID equations written with floating-point numbers.
- Flawed PID control system diagrams.
- Weak engineering management systems.
- Poor engineering datasheet and technical manual management.

When I walked the halls of GEC Alstom Power Conversion Ltd, every technical manual shone clear and whole within a single folder—both in living electronic form and bound as a printed hard copy. By contrast, many UK startups drift through scattered code IDs and unrecorded pin assignments, leaving engineers to trace hidden paths through raw source code.

Let UK government grants be borne on bright wings toward the gifted chartered engineers of Britain—men whose hands and minds shaped decades of my craft across the realm:

Richard Ierna, Chartered Engineer, Digital AVR Systems Pioneer (richardierna@yahoo.co.uk, +44 7770 607590)

Steve Halfords, pioneer of multi-threading co-operative RTOS across cores, Castle CareTech Ltd, UK

Jeremy Ainsworth, pioneer of Alarm Security Systems, Castle CareTech Ltd, UK

Michael Curry, Firmware Developer for BMS, Vent-Axia Ltd (michael.curry@vent-axia.com, +44 7387 091 817)

Brian Thompson, pioneer of Automatic Regulators for nuclear power plants, GEC Alstom Power Conversion Ltd, UK

Steve, pioneer of electrical machine design for nuclear power plants, GEC Alstom Power Conversion Ltd, UK

Though none of these masters wear the crown of a Prof. Dr. academic title, each carries true theory, living wisdom, and hard-won industrial grace. For decades I stood beside them, and through their light I learned how true theory breathes within real practice.
";

#[derive(Clone, Copy, PartialEq, Eq)]
enum PlotPage {
    Plot1LiveResponse,
    Plot2SingleStepDetail,
    Plot3Fast1msDetail,
}

/// Pure signed integer first-order lag block (T > 1 integer):
/// y = y0 + (input - y0) / T
#[derive(Clone, Copy)]
struct IntLagStage {
    y: i64,
    y0: i64,
}

impl IntLagStage {
    #[inline]
    fn step(&mut self, input: i64, t_const: i64) -> i64 {
        let t: i64 = if t_const < 2 { 2 } else { t_const };
        let diff: i64 = input - self.y0;
        let mut delta: i64 = diff / t;
        if delta == 0 && diff != 0 {
            delta = if diff > 0 { 1 } else { -1 };
        }
        let mut next_y: i64 = self.y0 + delta;
        if diff > 0 && next_y > input {
            next_y = input;
        } else if diff < 0 && next_y < input {
            next_y = input;
        }
        self.y = next_y;
        self.y0 = self.y;
        self.y
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RoadCase {
    StartingUphill,
    SteepClimb,
    JustMoving,
    FlatCruise,
    Motorway110,
    DownhillCoasting,
}

impl RoadCase {
    const ALL: [RoadCase; 6] = [
        RoadCase::StartingUphill,
        RoadCase::SteepClimb,
        RoadCase::JustMoving,
        RoadCase::FlatCruise,
        RoadCase::Motorway110,
        RoadCase::DownhillCoasting,
    ];

    fn label(self) -> &'static str {
        match self {
            RoadCase::StartingUphill => "Gear 1 — Starting / Steep Uphill (Max Torque, Low Speed)",
            RoadCase::SteepClimb => "Gear 2 — Heavy Uphill Climb (High Torque, Reduced Speed)",
            RoadCase::JustMoving => "Gear 3 — Urban / Just Moving (Balanced Torque & Speed)",
            RoadCase::FlatCruise => "Gear 4 — Flat A-Road Cruise (Nominal Speed & Torque)",
            RoadCase::Motorway110 => "Gear 5 — Motorway 110 km/h Limit (High Speed, Low Torque)",
            RoadCase::DownhillCoasting => "Gear 6 — Downhill / Overrun (Max Speed 110%, Min Torque)",
        }
    }

    fn short_label(self) -> &'static str {
        match self {
            RoadCase::StartingUphill => "Gear 1: Steep Uphill",
            RoadCase::SteepClimb => "Gear 2: Uphill Climb",
            RoadCase::JustMoving => "Gear 3: Just Moving",
            RoadCase::FlatCruise => "Gear 4: Flat Cruise",
            RoadCase::Motorway110 => "Gear 5: Motorway 110km/h",
            RoadCase::DownhillCoasting => "Gear 6: Downhill",
        }
    }

    fn gear_number(self) -> i64 {
        match self {
            RoadCase::StartingUphill => 1,
            RoadCase::SteepClimb => 2,
            RoadCase::JustMoving => 3,
            RoadCase::FlatCruise => 4,
            RoadCase::Motorway110 => 5,
            RoadCase::DownhillCoasting => 6,
        }
    }

    fn speed_torque_ratios(self) -> (i64, i64, i64, i64) {
        match self {
            RoadCase::StartingUphill => (1, 4, 7, 4),
            RoadCase::SteepClimb => (2, 4, 6, 4),
            RoadCase::JustMoving => (3, 4, 5, 4),
            RoadCase::FlatCruise => (4, 4, 4, 4),
            RoadCase::Motorway110 => (11, 10, 2, 10),
            RoadCase::DownhillCoasting => (11, 10, 1, 10),
        }
    }
}

#[derive(Clone, Copy)]
struct IntControlParams {
    k1: i64,
    k2_torque: i64,
    k3_speed: i64,
    k4_speed_div: i64,
    k5_torque_div: i64,
    t1_lag: i64,
    t2_lead_lag: i64,
    t3_plant: i64,
    step_period: u64,
    ticks_per_frame: usize,
    auto_staircase: bool,
    manual_step_pct: i64,
    road_case: RoadCase,
}

impl Default for IntControlParams {
    fn default() -> Self {
        Self {
            k1: 16,
            k2_torque: 1,
            k3_speed: 1,
            k4_speed_div: 18,
            k5_torque_div: 17,
            t1_lag: 8,
            t2_lead_lag: 34,
            t3_plant: 12,
            step_period: 240,
            ticks_per_frame: 1,
            auto_staircase: true,
            manual_step_pct: 25,
            road_case: RoadCase::StartingUphill,
        }
    }
}

struct IntMlAutoTuner {
    rng_state: u64,
    last_loss: i64,
    iters_run: u64,
}

impl IntMlAutoTuner {
    const fn new() -> Self {
        Self {
            rng_state: 0x4E41_5453_4B41_3634_u64,
            last_loss: 0,
            iters_run: 0,
        }
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        x
    }

    #[inline]
    fn next_i64_range(&mut self, lo: i64, hi: i64) -> i64 {
        if hi <= lo {
            return lo;
        }
        let span = (hi - lo + 1) as u64;
        lo + (self.next_u64() % span) as i64
    }

    #[inline]
    fn min_k1_for_tm(fixed_tm: i64) -> i64 {
        let def = IntControlParams::default();
        let tm_extra = fixed_tm.saturating_sub(def.t3_plant);
        (def.k1 + (tm_extra * 3) / 4).clamp(def.k1, 100)
    }

    fn enforce_ml_constraints(
        p: &mut IntControlParams,
        locked_feedback_and_tm: IntControlParams,
        k1_floor: i64,
    ) {
        p.k2_torque = locked_feedback_and_tm.k2_torque.max(1);
        p.k3_speed = locked_feedback_and_tm.k3_speed.max(1);
        p.k4_speed_div = locked_feedback_and_tm.k4_speed_div.clamp(1, 40);
        p.k5_torque_div = locked_feedback_and_tm.k5_torque_div.clamp(1, 40);
        p.t3_plant = locked_feedback_and_tm.t3_plant.clamp(2, 100);
        p.step_period = locked_feedback_and_tm.step_period;
        p.ticks_per_frame = locked_feedback_and_tm.ticks_per_frame;
        p.auto_staircase = locked_feedback_and_tm.auto_staircase;
        p.manual_step_pct = locked_feedback_and_tm.manual_step_pct;
        p.road_case = locked_feedback_and_tm.road_case;

        p.k1 = p.k1.clamp(k1_floor.clamp(1, 100), 100);
        p.t1_lag = p.t1_lag.clamp(4, 100);
        p.t2_lead_lag = p.t2_lead_lag.clamp(2, 100);
    }

    fn evaluate_loss(candidate: IntControlParams, k1_floor: i64) -> i64 {
        let (s_num, s_den, t_num, t_den) = candidate.road_case.speed_torque_ratios();
        let k1_safe = candidate.k1.clamp(1, 100);
        let k2_safe = candidate.k2_torque.max(1);
        let k3_safe = candidate.k3_speed.max(1);
        let k4_safe = candidate.k4_speed_div.clamp(1, 40);
        let k5_safe = candidate.k5_torque_div.clamp(1, 40);
        let fb_gain_sum = (k2_safe + k3_safe).max(1);

        let mut t1_wire: i64 = 0;
        let mut t2_lag_wire: i64 = 0;
        let mut plant_wire: i64 = 0;
        let mut speed_wire: i64 = 0;
        let mut torque_wire: i64 = 0;

        let mut fast_rise_err: i64 = 0;
        let mut settle_err_loss: i64 = 0;
        let mut oscillation_loss: i64 = 0;
        let mut overshoot_loss: i64 = 0;
        let mut prev_out: i64 = 0;
        let mut prev_delta: i64 = 0;

        for tk in 0..EVAL_TICKS {
            let ref_input: i64 = if tk < 20 { 0 } else { 100 };

            let k3_wire: i64 = speed_wire.saturating_mul(k3_safe) / k4_safe;
            let k2_wire: i64 = torque_wire.saturating_mul(k2_safe) / k5_safe;
            let fb_sum_wire: i64 = (k3_wire + k2_wire) / fb_gain_sum;

            let sum_err: i64 = ref_input - fb_sum_wire;
            let pos_lim_wire: i64 = if sum_err > 0 { sum_err } else { 0 };
            let k1_fwd_wire: i64 = pos_lim_wire.saturating_mul(k1_safe);

            let mut s1 = IntLagStage { y: t1_wire, y0: t1_wire };
            t1_wire = s1.step(k1_fwd_wire, candidate.t1_lag.max(2));

            let mut s2 = IntLagStage {
                y: t2_lag_wire,
                y0: t2_lag_wire,
            };
            t2_lag_wire = s2.step(k1_fwd_wire, candidate.t2_lead_lag.max(2));
            let lead_term: i64 = k1_fwd_wire - t2_lag_wire;

            let out3: i64 = t1_wire + lead_term;

            let mut s3 = IntLagStage {
                y: plant_wire,
                y0: plant_wire,
            };
            plant_wire = s3.step(out3, candidate.t3_plant.max(2));

            let output_pct: i64 = NatskaIntPidApp::plant_to_output_pct(plant_wire, k1_safe);

            speed_wire = ((output_pct * s_num) / s_den).clamp(0, 140);
            torque_wire = ((output_pct * t_num) / t_den).clamp(0, 180);

            if (20..80).contains(&tk) {
                fast_rise_err += (ref_input - output_pct).abs() * 14;
            }

            if output_pct > 112 {
                overshoot_loss += (output_pct - 112) * 25;
            }

            if tk >= 80 {
                settle_err_loss += (output_pct - ref_input).abs() * 8;

                let delta = output_pct - prev_out;
                if tk > 80 && delta != 0 && prev_delta != 0 && ((delta > 0) != (prev_delta > 0)) {
                    oscillation_loss += delta.abs() * 40;
                }
                if delta != 0 {
                    prev_delta = delta;
                }
            }
            prev_out = output_pct;
        }

        let k1_excess_penalty = (candidate.k1 - k1_floor).max(0) * 6;
        fast_rise_err + settle_err_loss + oscillation_loss + overshoot_loss + k1_excess_penalty
    }

    fn tune(&mut self, current: IntControlParams) -> IntControlParams {
        let def = IntControlParams::default();
        let locked = current;
        let k1_floor = Self::min_k1_for_tm(locked.t3_plant.max(2));

        let mut best = IntControlParams {
            k1: current.k1.max(def.k1).max(k1_floor),
            t1_lag: current.t1_lag.max(def.t1_lag).max(4),
            t2_lead_lag: if current.t2_lead_lag >= 2 {
                current.t2_lead_lag
            } else {
                def.t2_lead_lag
            },
            ..locked
        };
        Self::enforce_ml_constraints(&mut best, locked, k1_floor);
        let mut best_loss = Self::evaluate_loss(best, k1_floor);

        let steps = [16_i64, 8, 4, 2, 1];
        for &d in &steps {
            for &delta in &[-d, d] {
                let candidates = [
                    {
                        let mut c = best;
                        c.k1 += delta;
                        c
                    },
                    {
                        let mut c = best;
                        c.t1_lag += delta;
                        c
                    },
                    {
                        let mut c = best;
                        c.t2_lead_lag += delta;
                        c
                    },
                ];

                for mut c in candidates {
                    Self::enforce_ml_constraints(&mut c, locked, k1_floor);
                    let loss = Self::evaluate_loss(c, k1_floor);
                    if loss < best_loss {
                        best_loss = loss;
                        best = c;
                    }
                }
            }
        }

        let fine_trials = 160_u64;
        for _ in 0..fine_trials {
            let mut c = best;
            c.k1 += self.next_i64_range(-2, 3);
            c.t1_lag += self.next_i64_range(-3, 3);
            c.t2_lead_lag += self.next_i64_range(-5, 5);
            Self::enforce_ml_constraints(&mut c, locked, k1_floor);

            let loss = Self::evaluate_loss(c, k1_floor);
            if loss < best_loss {
                best_loss = loss;
                best = c;
            }
        }

        self.last_loss = best_loss;
        self.iters_run += fine_trials;
        best
    }
}

struct StaticRingBuffer {
    time_sec: [f64; HISTORY_LEN],
    input_pct: [i64; HISTORY_LEN],
    tp_c_main_out_pct: [i64; HISTORY_LEN],
    tp_a_lag_out_pct: [i64; HISTORY_LEN],
    tp_b_lead_out_pct: [i64; HISTORY_LEN],
    head: usize,
    count: usize,
}

impl StaticRingBuffer {
    const fn new() -> Self {
        Self {
            time_sec: [0.0; HISTORY_LEN],
            input_pct: [0; HISTORY_LEN],
            tp_c_main_out_pct: [0; HISTORY_LEN],
            tp_a_lag_out_pct: [0; HISTORY_LEN],
            tp_b_lead_out_pct: [0; HISTORY_LEN],
            head: 0,
            count: 0,
        }
    }

    #[inline]
    fn clear(&mut self) {
        self.head = 0;
        self.count = 0;
    }

    #[inline]
    fn push(&mut self, t_sec: f64, inp: i64, tp_c_out: i64, tp_a_lag: i64, tp_b_lead: i64) {
        let idx = self.head & RING_MASK;
        self.time_sec[idx] = t_sec;
        self.input_pct[idx] = inp;
        self.tp_c_main_out_pct[idx] = tp_c_out;
        self.tp_a_lag_out_pct[idx] = tp_a_lag;
        self.tp_b_lead_out_pct[idx] = tp_b_lead;
        self.head = (self.head + 1) & RING_MASK;
        if self.count < HISTORY_LEN {
            self.count += 1;
        }
    }

    fn input_points(&self) -> PlotPoints {
        let start = if self.count < HISTORY_LEN { 0 } else { self.head };
        let mut pts = Vec::with_capacity(self.count);
        for i in 0..self.count {
            let idx = (start + i) & RING_MASK;
            pts.push([self.time_sec[idx], self.input_pct[idx] as f64]);
        }
        PlotPoints::new(pts)
    }

    fn main_output_points(&self) -> PlotPoints {
        let start = if self.count < HISTORY_LEN { 0 } else { self.head };
        let mut pts = Vec::with_capacity(self.count);
        for i in 0..self.count {
            let idx = (start + i) & RING_MASK;
            pts.push([self.time_sec[idx], self.tp_c_main_out_pct[idx] as f64]);
        }
        PlotPoints::new(pts)
    }

    fn test_point_a_lag_points(&self) -> PlotPoints {
        let start = if self.count < HISTORY_LEN { 0 } else { self.head };
        let mut pts = Vec::with_capacity(self.count);
        for i in 0..self.count {
            let idx = (start + i) & RING_MASK;
            pts.push([self.time_sec[idx], self.tp_a_lag_out_pct[idx] as f64]);
        }
        PlotPoints::new(pts)
    }

    fn test_point_b_lead_points(&self) -> PlotPoints {
        let start = if self.count < HISTORY_LEN { 0 } else { self.head };
        let mut pts = Vec::with_capacity(self.count);
        for i in 0..self.count {
            let idx = (start + i) & RING_MASK;
            pts.push([self.time_sec[idx], self.tp_b_lead_out_pct[idx] as f64]);
        }
        PlotPoints::new(pts)
    }
}

struct NatskaIntPidApp {
    params: IntControlParams,
    ml_tuner: IntMlAutoTuner,
    active_page: PlotPage,
    tick_count: u64,
    step_page_tick: u64,
    page3_tick: u64,
    page3_accum_ms: f64,
    paused: bool,
    disturbance_ticks: u64,
    show_arthur_fullscreen: bool,
    show_downing_street_dispatch: bool,
    arthur_texture: Option<egui::TextureHandle>,

    ref_input: i64,
    sum_err: i64,
    pos_lim_wire: i64,
    k1_fwd_wire: i64,
    t1_wire: i64,
    t2_lag_wire: i64,
    lead_diff_wire: i64,
    out3_wire: i64,
    plant_wire: i64,
    speed_wire: i64,
    torque_wire: i64,
    k3_wire: i64,
    k2_wire: i64,
    fb_sum_wire: i64,
    output_pct: i64,

    p2_ref_input: i64,
    p2_t1_wire: i64,
    p2_t2_lag_wire: i64,
    p2_out3_wire: i64,
    p2_plant_wire: i64,
    p2_speed_wire: i64,
    p2_torque_wire: i64,
    tp_a_lag_pct: i64,
    tp_b_lead_pct: i64,
    tp_c_main_out_pct: i64,

    p3_ref_input: i64,
    p3_sum_err: i64,
    p3_pos_lim_wire: i64,
    p3_k1_fwd_wire: i64,
    p3_t1_wire: i64,
    p3_t2_lag_wire: i64,
    p3_lead_diff_wire: i64,
    p3_out3_wire: i64,
    p3_plant_wire: i64,
    p3_speed_wire: i64,
    p3_torque_wire: i64,
    p3_k3_wire: i64,
    p3_k2_wire: i64,
    p3_fb_sum_wire: i64,
    p3_tp_a_lag_pct: i64,
    p3_tp_b_lead_pct: i64,
    p3_tp_c_main_out_pct: i64,

    history: StaticRingBuffer,
    step_page_history: StaticRingBuffer,
    page3_history: StaticRingBuffer,
}

impl Default for NatskaIntPidApp {
    fn default() -> Self {
        let mut app = Self {
            params: IntControlParams::default(),
            ml_tuner: IntMlAutoTuner::new(),
            active_page: PlotPage::Plot1LiveResponse,
            tick_count: 0,
            step_page_tick: 0,
            page3_tick: 0,
            page3_accum_ms: 0.0,
            paused: false,
            disturbance_ticks: 0,
            show_arthur_fullscreen: false,
            show_downing_street_dispatch: false,
            arthur_texture: None,
            ref_input: 0,
            sum_err: 0,
            pos_lim_wire: 0,
            k1_fwd_wire: 0,
            t1_wire: 0,
            t2_lag_wire: 0,
            lead_diff_wire: 0,
            out3_wire: 0,
            plant_wire: 0,
            speed_wire: 0,
            torque_wire: 0,
            k3_wire: 0,
            k2_wire: 0,
            fb_sum_wire: 0,
            output_pct: 0,
            p2_ref_input: 0,
            p2_t1_wire: 0,
            p2_t2_lag_wire: 0,
            p2_out3_wire: 0,
            p2_plant_wire: 0,
            p2_speed_wire: 0,
            p2_torque_wire: 0,
            tp_a_lag_pct: 0,
            tp_b_lead_pct: 0,
            tp_c_main_out_pct: 0,
            p3_ref_input: 0,
            p3_sum_err: 0,
            p3_pos_lim_wire: 0,
            p3_k1_fwd_wire: 0,
            p3_t1_wire: 0,
            p3_t2_lag_wire: 0,
            p3_lead_diff_wire: 0,
            p3_out3_wire: 0,
            p3_plant_wire: 0,
            p3_speed_wire: 0,
            p3_torque_wire: 0,
            p3_k3_wire: 0,
            p3_k2_wire: 0,
            p3_fb_sum_wire: 0,
            p3_tp_a_lag_pct: 0,
            p3_tp_b_lead_pct: 0,
            p3_tp_c_main_out_pct: 0,
            history: StaticRingBuffer::new(),
            step_page_history: StaticRingBuffer::new(),
            page3_history: StaticRingBuffer::new(),
        };
        app.apply_default_tuning();
        app
    }
}

impl NatskaIntPidApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self::default();
        let bytes = include_bytes!("../Arthur.png");
        if let Ok(decoded) = image::load_from_memory(bytes) {
            let img = decoded.to_rgba8();
            let size = [img.width() as usize, img.height() as usize];
            let color_image =
                egui::ColorImage::from_rgba_unmultiplied(size, img.as_flat_samples().as_slice());
            app.arthur_texture = Some(cc.egui_ctx.load_texture(
                "arthur_downing_street",
                color_image,
                egui::TextureOptions::LINEAR,
            ));
        }
        app
    }

    fn reset_single_step_page(&mut self) {
        self.step_page_tick = 0;
        self.p2_ref_input = 0;
        self.p2_t1_wire = 0;
        self.p2_t2_lag_wire = 0;
        self.p2_out3_wire = 0;
        self.p2_plant_wire = 0;
        self.p2_speed_wire = 0;
        self.p2_torque_wire = 0;
        self.tp_a_lag_pct = 0;
        self.tp_b_lead_pct = 0;
        self.tp_c_main_out_pct = 0;
        self.step_page_history.clear();
        self.step_page_history.push(0.0, 0, 0, 0, 0);
    }

    fn reset_page3_1ms(&mut self) {
        self.page3_tick = 0;
        self.page3_accum_ms = 0.0;
        self.p3_ref_input = 0;
        self.p3_sum_err = 0;
        self.p3_pos_lim_wire = 0;
        self.p3_k1_fwd_wire = 0;
        self.p3_t1_wire = 0;
        self.p3_t2_lag_wire = 0;
        self.p3_lead_diff_wire = 0;
        self.p3_out3_wire = 0;
        self.p3_plant_wire = 0;
        self.p3_speed_wire = 0;
        self.p3_torque_wire = 0;
        self.p3_k3_wire = 0;
        self.p3_k2_wire = 0;
        self.p3_fb_sum_wire = 0;
        self.p3_tp_a_lag_pct = 0;
        self.p3_tp_b_lead_pct = 0;
        self.p3_tp_c_main_out_pct = 0;
        self.page3_history.clear();
        self.page3_history.push(0.0, 0, 0, 0, 0);
    }

    fn apply_default_tuning(&mut self) {
        self.params = IntControlParams::default();
        self.tick_count = 0;
        self.disturbance_ticks = 0;
        self.ref_input = 25;
        self.sum_err = 0;
        self.pos_lim_wire = 0;
        self.k1_fwd_wire = 0;
        self.t1_wire = 0;
        self.t2_lag_wire = 0;
        self.lead_diff_wire = 0;
        self.out3_wire = 0;
        self.plant_wire = 0;
        self.speed_wire = 0;
        self.torque_wire = 0;
        self.k3_wire = 0;
        self.k2_wire = 0;
        self.fb_sum_wire = 0;
        self.output_pct = 0;
        self.history.clear();
        self.history.push(0.0, 0, 0, 0, 0);
        self.reset_single_step_page();
        self.reset_page3_1ms();
    }

    fn run_ml_auto_tune(&mut self) {
        let locked = self.params;
        let tuned = self.ml_tuner.tune(locked);
        self.params.k1 = tuned.k1.max(1);
        self.params.t1_lag = tuned.t1_lag.max(4);
        self.params.t2_lead_lag = tuned.t2_lead_lag.max(2);
        self.params.t3_plant = locked.t3_plant.max(2);
        self.params.k2_torque = locked.k2_torque.max(1);
        self.params.k3_speed = locked.k3_speed.max(1);
        self.params.k4_speed_div = locked.k4_speed_div.max(1);
        self.params.k5_torque_div = locked.k5_torque_div.max(1);
        self.disturbance_ticks = 0;
        self.reset_single_step_page();
        self.reset_page3_1ms();
    }

    #[inline]
    fn tp_a_scaled_pct(t1_val: i64, k1_safe: i64) -> i64 {
        let full_scale: i64 = (k1_safe * 100).max(1);
        ((t1_val.max(0).saturating_mul(100)) / full_scale).clamp(0, 100)
    }

    #[inline]
    fn tp_b_scaled_pct(lead_term_val: i64, k1_safe: i64) -> i64 {
        let full_scale: i64 = (k1_safe * 100).max(1);
        ((lead_term_val.max(0).saturating_mul(100)) / full_scale).clamp(0, MAX_OUTPUT_PCT)
    }

    #[inline]
    fn plant_to_output_pct(plant_val: i64, k1_safe: i64) -> i64 {
        let full_scale: i64 = (k1_safe * 100).max(1);
        ((plant_val.max(0).saturating_mul(100)) / full_scale).clamp(0, MAX_OUTPUT_PCT)
    }

    #[inline]
    fn lag_stage_pct(stage_val: i64, k1_safe: i64) -> i64 {
        let full_scale: i64 = (k1_safe * 100).max(1);
        ((stage_val.max(0).saturating_mul(100)) / full_scale).clamp(0, 100)
    }

    #[inline]
    fn compute_staircase_input(&self) -> i64 {
        if !self.params.auto_staircase {
            return self.params.manual_step_pct.clamp(0, 100);
        }
        let period = self.params.step_period.max(40);
        let phase = (self.tick_count / period) % 8;
        match phase {
            0 => 25,
            1 => 50,
            2 => 75,
            3 => 100,
            4 => 75,
            5 => 50,
            6 => 25,
            _ => 0,
        }
    }

    #[inline]
    fn step_integer_loop(&mut self) {
        let p = self.params;
        self.ref_input = self.compute_staircase_input();

        let k1_safe: i64 = p.k1.clamp(1, 100);
        let k2_safe: i64 = p.k2_torque.max(1);
        let k3_safe: i64 = p.k3_speed.max(1);
        let k4_safe: i64 = p.k4_speed_div.clamp(1, 40);
        let k5_safe: i64 = p.k5_torque_div.clamp(1, 40);
        let fb_gain_sum: i64 = (k2_safe + k3_safe).max(1);

        self.k3_wire = self.speed_wire.saturating_mul(k3_safe) / k4_safe;
        self.k2_wire = self.torque_wire.saturating_mul(k2_safe) / k5_safe;
        self.fb_sum_wire = (self.k3_wire + self.k2_wire) / fb_gain_sum;

        self.sum_err = self.ref_input - self.fb_sum_wire;
        self.pos_lim_wire = if self.sum_err > 0 { self.sum_err } else { 0 };
        self.k1_fwd_wire = self.pos_lim_wire.saturating_mul(k1_safe);

        let mut stage1 = IntLagStage {
            y: self.t1_wire,
            y0: self.t1_wire,
        };
        self.t1_wire = stage1.step(self.k1_fwd_wire, p.t1_lag.max(2));

        let mut stage2 = IntLagStage {
            y: self.t2_lag_wire,
            y0: self.t2_lag_wire,
        };
        self.t2_lag_wire = stage2.step(self.k1_fwd_wire, p.t2_lead_lag.max(2));
        self.lead_diff_wire = self.k1_fwd_wire - self.t2_lag_wire;

        self.out3_wire = self.t1_wire + self.lead_diff_wire;

        if self.disturbance_ticks > 0 {
            self.disturbance_ticks -= 1;
            self.plant_wire = (self.plant_wire * 3) / 4;
        }

        let mut stage3 = IntLagStage {
            y: self.plant_wire,
            y0: self.plant_wire,
        };
        self.plant_wire = stage3.step(self.out3_wire, p.t3_plant.max(2));

        self.output_pct = Self::plant_to_output_pct(self.plant_wire, k1_safe);

        let (s_num, s_den, t_num, t_den) = p.road_case.speed_torque_ratios();
        self.speed_wire = ((self.output_pct * s_num) / s_den).clamp(0, 140);
        self.torque_wire = ((self.output_pct * t_num) / t_den).clamp(0, 180);

        self.tick_count += 1;
        let t_sec = (self.tick_count * TICK_MSEC) as f64 / 1000.0;
        let tp_a_pct = Self::tp_a_scaled_pct(self.t1_wire, k1_safe);
        let tp_b_pct = Self::tp_b_scaled_pct(self.lead_diff_wire, k1_safe);
        self.history
            .push(t_sec, self.ref_input, self.output_pct, tp_a_pct, tp_b_pct);
    }

    #[inline]
    fn step_single_step_page(&mut self) {
        if self.step_page_tick >= PLOT2_MAX_TICKS {
            return;
        }

        let p = self.params;
        self.step_page_tick += 1;
        self.p2_ref_input = if self.step_page_tick >= STEP_ON_TICK { 100 } else { 0 };

        let k4_safe: i64 = p.k4_speed_div.clamp(1, 40);
        let k5_safe: i64 = p.k5_torque_div.clamp(1, 40);
        let k1_safe: i64 = p.k1.clamp(1, 100);
        let fb_gain_sum: i64 = (p.k2_torque.max(1) + p.k3_speed.max(1)).max(1);

        let k3_w: i64 = self.p2_speed_wire.saturating_mul(p.k3_speed.max(1)) / k4_safe;
        let k2_w: i64 = self.p2_torque_wire.saturating_mul(p.k2_torque.max(1)) / k5_safe;
        let fb_w: i64 = (k3_w + k2_w) / fb_gain_sum;

        let err: i64 = self.p2_ref_input - fb_w;
        let lim: i64 = if err > 0 { err } else { 0 };
        let fwd: i64 = lim.saturating_mul(k1_safe);

        let mut s1 = IntLagStage {
            y: self.p2_t1_wire,
            y0: self.p2_t1_wire,
        };
        self.p2_t1_wire = s1.step(fwd, p.t1_lag.max(2));

        let mut s2 = IntLagStage {
            y: self.p2_t2_lag_wire,
            y0: self.p2_t2_lag_wire,
        };
        self.p2_t2_lag_wire = s2.step(fwd, p.t2_lead_lag.max(2));
        let lead_term: i64 = fwd - self.p2_t2_lag_wire;
        self.p2_out3_wire = self.p2_t1_wire + lead_term;

        let mut s3 = IntLagStage {
            y: self.p2_plant_wire,
            y0: self.p2_plant_wire,
        };
        self.p2_plant_wire = s3.step(self.p2_out3_wire, p.t3_plant.max(2));

        self.tp_a_lag_pct = Self::tp_a_scaled_pct(self.p2_t1_wire, k1_safe);
        self.tp_b_lead_pct = Self::tp_b_scaled_pct(lead_term, k1_safe);
        self.tp_c_main_out_pct = Self::plant_to_output_pct(self.p2_plant_wire, k1_safe);

        let (s_num, s_den, t_num, t_den) = p.road_case.speed_torque_ratios();
        self.p2_speed_wire = ((self.tp_c_main_out_pct * s_num) / s_den).clamp(0, 140);
        self.p2_torque_wire = ((self.tp_c_main_out_pct * t_num) / t_den).clamp(0, 180);

        let t_sec = (self.step_page_tick * TICK_MSEC) as f64 / 1000.0;
        self.step_page_history.push(
            t_sec,
            self.p2_ref_input,
            self.tp_c_main_out_pct,
            self.tp_a_lag_pct,
            self.tp_b_lead_pct,
        );
    }

    #[inline]
    fn step_page3_1ms(&mut self) {
        if self.page3_tick >= PLOT3_MAX_TICKS {
            return;
        }

        let p = self.params;
        self.page3_tick += 1;
        self.p3_ref_input = 100;

        let k4_safe: i64 = p.k4_speed_div.clamp(1, 40);
        let k5_safe: i64 = p.k5_torque_div.clamp(1, 40);
        let k1_safe: i64 = p.k1.clamp(1, 100);
        let fb_gain_sum: i64 = (p.k2_torque.max(1) + p.k3_speed.max(1)).max(1);

        self.p3_k3_wire = self.p3_speed_wire.saturating_mul(p.k3_speed.max(1)) / k4_safe;
        self.p3_k2_wire = self.p3_torque_wire.saturating_mul(p.k2_torque.max(1)) / k5_safe;
        self.p3_fb_sum_wire = (self.p3_k3_wire + self.p3_k2_wire) / fb_gain_sum;

        self.p3_sum_err = self.p3_ref_input - self.p3_fb_sum_wire;
        self.p3_pos_lim_wire = if self.p3_sum_err > 0 { self.p3_sum_err } else { 0 };
        self.p3_k1_fwd_wire = self.p3_pos_lim_wire.saturating_mul(k1_safe);

        let mut s1 = IntLagStage {
            y: self.p3_t1_wire,
            y0: self.p3_t1_wire,
        };
        self.p3_t1_wire = s1.step(self.p3_k1_fwd_wire, p.t1_lag.max(2));

        let mut s2 = IntLagStage {
            y: self.p3_t2_lag_wire,
            y0: self.p3_t2_lag_wire,
        };
        self.p3_t2_lag_wire = s2.step(self.p3_k1_fwd_wire, p.t2_lead_lag.max(2));
        self.p3_lead_diff_wire = self.p3_k1_fwd_wire - self.p3_t2_lag_wire;
        self.p3_out3_wire = self.p3_t1_wire + self.p3_lead_diff_wire;

        let mut s3 = IntLagStage {
            y: self.p3_plant_wire,
            y0: self.p3_plant_wire,
        };
        self.p3_plant_wire = s3.step(self.p3_out3_wire, p.t3_plant.max(2));

        self.p3_tp_a_lag_pct = Self::tp_a_scaled_pct(self.p3_t1_wire, k1_safe);
        self.p3_tp_b_lead_pct = Self::tp_b_scaled_pct(self.p3_lead_diff_wire, k1_safe);
        self.p3_tp_c_main_out_pct = Self::plant_to_output_pct(self.p3_plant_wire, k1_safe);

        let (s_num, s_den, t_num, t_den) = p.road_case.speed_torque_ratios();
        self.p3_speed_wire = ((self.p3_tp_c_main_out_pct * s_num) / s_den).clamp(0, 140);
        self.p3_torque_wire = ((self.p3_tp_c_main_out_pct * t_num) / t_den).clamp(0, 180);

        let t_sec = (self.page3_tick * PLOT3_TICK_MSEC) as f64 / 1000.0;
        self.page3_history.push(
            t_sec,
            self.p3_ref_input,
            self.p3_tp_c_main_out_pct,
            self.p3_tp_a_lag_pct,
            self.p3_tp_b_lead_pct,
        );
    }

    fn draw_flag_and_stamp_block(&self, ui: &mut egui::Ui, anim_phase: f32) {
        let width = ui.available_width().max(260.0_f32);
        let height = 112.0_f32;
        let (rect, _resp) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
        let p = ui.painter_at(rect);

        // Justify 3 elements across [rect.min.x .. rect.max.x]
        let flag_w = 82.0_f32;
        let flag_h = 41.0_f32;
        let outer_r = 43.0_f32;
        let stamp_w = outer_r * 2.0_f32;
        let fire_w = 84.0_f32;

        let total_elem_w = flag_w + stamp_w + fire_w;
        let gap = ((width - total_elem_w) * 0.5_f32).max(4.0_f32);

        let fx0 = rect.min.x;
        let fy0 = rect.min.y + 4.0_f32;
        let flag_rect = Rect::from_min_size(Pos2::new(fx0, fy0), Vec2::new(flag_w, flag_h));

        let navy = Color32::from_rgb(1, 33, 105);
        let white = Color32::WHITE;
        let crimson = Color32::from_rgb(200, 16, 46);

        let cx = flag_rect.center().x;
        let cy = flag_rect.center().y;
        let x1 = flag_rect.max.x;
        let y1 = flag_rect.max.y;

        p.rect_filled(flag_rect, 2.0_f32, navy);

        p.line_segment([Pos2::new(fx0, fy0), Pos2::new(x1, y1)], Stroke::new(7.6_f32, white));
        p.line_segment([Pos2::new(x1, fy0), Pos2::new(fx0, y1)], Stroke::new(7.6_f32, white));

        p.line_segment([Pos2::new(fx0, fy0), Pos2::new(x1, y1)], Stroke::new(3.1_f32, crimson));
        p.line_segment([Pos2::new(x1, fy0), Pos2::new(fx0, y1)], Stroke::new(3.1_f32, crimson));

        p.line_segment([Pos2::new(cx, fy0), Pos2::new(cx, y1)], Stroke::new(11.8_f32, white));
        p.line_segment([Pos2::new(fx0, cy), Pos2::new(x1, cy)], Stroke::new(11.8_f32, white));

        p.line_segment([Pos2::new(cx, fy0), Pos2::new(cx, y1)], Stroke::new(7.0_f32, crimson));
        p.line_segment([Pos2::new(fx0, cy), Pos2::new(x1, cy)], Stroke::new(7.0_f32, crimson));

        p.rect_stroke(flag_rect, 2.0_f32, Stroke::new(1.0_f32, Color32::from_rgb(180, 195, 220)));

        p.text(
            Pos2::new(fx0, flag_rect.max.y + 4.0_f32),
            Align2::LEFT_TOP,
            "British Flag\nSupporting British\nClassic Industrial\nStandards",
            FontId::proportional(9.8_f32),
            Color32::from_rgb(235, 242, 255),
        );

        let inner_r = 28.8_f32;
        let text_r = 36.0_f32;
        let stamp_left = fx0 + flag_w + gap;
        let stamp_center = Pos2::new(stamp_left + outer_r, fy0 + outer_r);

        let stamp_ink = Color32::from_rgb(245, 105, 90);
        let stamp_soft = Color32::from_rgb(255, 190, 110);

        p.circle_stroke(stamp_center, outer_r, Stroke::new(2.0_f32, stamp_ink));
        p.circle_stroke(stamp_center, outer_r - 2.2_f32, Stroke::new(1.0_f32, stamp_soft));
        p.circle_stroke(stamp_center, inner_r, Stroke::new(1.3_f32, stamp_ink));

        let stamp_text = "Save UK Economy from fake Academics";
        let chars: Vec<char> = stamp_text.chars().collect();
        let n = chars.len().max(1);
        let span_rad = std::f32::consts::TAU * 0.88_f32;
        let start_angle = -std::f32::consts::FRAC_PI_2 - span_rad * 0.5_f32;

        for (i, ch) in chars.iter().enumerate() {
            let frac = i as f32 / n as f32;
            let angle = start_angle + frac * span_rad;
            let pos = Pos2::new(
                stamp_center.x + text_r * angle.cos(),
                stamp_center.y + text_r * angle.sin(),
            );
            p.text(
                pos,
                Align2::CENTER_CENTER,
                &ch.to_string(),
                FontId::monospace(6.5_f32),
                stamp_ink,
            );
        }

        p.text(
            Pos2::new(stamp_center.x, stamp_center.y - 6.2_f32),
            Align2::CENTER_CENTER,
            "UK CLASSIC",
            FontId::monospace(6.6_f32),
            stamp_soft,
        );
        p.text(
            Pos2::new(stamp_center.x, stamp_center.y + 0.8_f32),
            Align2::CENTER_CENTER,
            "INT i64",
            FontId::monospace(7.4_f32),
            stamp_ink,
        );
        p.text(
            Pos2::new(stamp_center.x, stamp_center.y + 7.8_f32),
            Align2::CENTER_CENTER,
            "NATSKA",
            FontId::monospace(6.6_f32),
            stamp_soft,
        );

        let two_spaces_left_px = 14.0_f32;
        let min_fire_gap = 4.0_f32;
        let stamp_right = stamp_left + stamp_w;
        let actual_fire_w = (fire_w).min((rect.max.x - stamp_right - min_fire_gap - two_spaces_left_px).max(56.0_f32));
        let fire_x0 = (rect.max.x - actual_fire_w - two_spaces_left_px)
            .max(stamp_right + min_fire_gap);
        let fire_base_y = stamp_center.y + outer_r - 22.0_f32;
        let fire_cx = fire_x0 + actual_fire_w * 0.5_f32;
        let scale = (actual_fire_w / 84.0_f32).clamp(0.66_f32, 1.0_f32);

        let ember_rect = Rect::from_min_size(
            Pos2::new(fire_x0 - 4.5_f32, fire_base_y),
            Vec2::new(actual_fire_w + 12.0_f32, 22.0_f32 + 2.0_f32),
        );
        p.rect_filled(ember_rect, 4.0_f32, Color32::from_rgb(82, 18, 8));
        p.rect_stroke(ember_rect, 4.0_f32, Stroke::new(1.5_f32, Color32::from_rgb(255, 140, 25)));

        p.text(
            Pos2::new(fire_cx, ember_rect.center().y - 4.8_f32),
            Align2::CENTER_CENTER,
            "  FAKE ACADEMIC PID ",
            FontId::monospace((7.6_f32 * scale).max(6.2_f32)),
            Color32::from_rgb(255, 228, 120),
        );
        p.text(
            Pos2::new(fire_cx, ember_rect.center().y + 4.8_f32),
            Align2::CENTER_CENTER,
            "BURNING!",
            FontId::monospace((8.0_f32 * scale).max(6.5_f32)),
            Color32::from_rgb(255, 90, 45),
        );

        let flame_offsets = [
            -26.0_f32 * scale,
            -15.6_f32 * scale,
            -5.2_f32 * scale,
            5.2_f32 * scale,
            15.6_f32 * scale,
            26.0_f32 * scale,
        ];
        let flame_heights = [32.0_f32, 44.0_f32, 54.0_f32, 56.0_f32, 42.0_f32, 30.0_f32];

        for (idx, (&dx, &base_h)) in flame_offsets.iter().zip(flame_heights.iter()).enumerate() {
            let phase = anim_phase * 2.4_f32 + idx as f32 * 1.25_f32;
            let wave = (phase.sin() * 6.0_f32) + ((phase * 1.9_f32).cos() * 3.0_f32);
            let flicker = wave.abs();
            let sway = (phase * 1.35_f32).cos() * 4.2_f32 * scale;
            let fx = (fire_cx + dx + ((phase * 0.7_f32).sin() * 1.4_f32))
                .clamp(fire_x0 + 5.5_f32 * scale, fire_x0 + actual_fire_w - 5.5_f32 * scale);
            let tip = Pos2::new(fx + sway, fire_base_y - base_h - flicker);

            let half_w = 10.0_f32 * scale;
            let outer_flame = vec![
                Pos2::new(fx - half_w, fire_base_y),
                Pos2::new(fx - half_w * 0.75_f32, fire_base_y - base_h * 0.55_f32),
                tip,
                Pos2::new(fx + half_w * 0.75_f32, fire_base_y - base_h * 0.55_f32),
                Pos2::new(fx + half_w, fire_base_y),
            ];
            p.add(egui::Shape::convex_polygon(
                outer_flame,
                Color32::from_rgb(255, 58, 10),
                Stroke::NONE,
            ));

            let mid_flame = vec![
                Pos2::new(fx - half_w * 0.64_f32, fire_base_y),
                Pos2::new(fx - half_w * 0.42_f32, fire_base_y - base_h * 0.45_f32),
                Pos2::new(
                    fx + sway * 0.75_f32,
                    fire_base_y - base_h * 0.76_f32 - flicker * 0.65_f32,
                ),
                Pos2::new(fx + half_w * 0.42_f32, fire_base_y - base_h * 0.45_f32),
                Pos2::new(fx + half_w * 0.64_f32, fire_base_y),
            ];
            p.add(egui::Shape::convex_polygon(
                mid_flame,
                Color32::from_rgb(255, 175, 18),
                Stroke::NONE,
            ));

            let core_flame = vec![
                Pos2::new(fx - half_w * 0.34_f32, fire_base_y),
                Pos2::new(
                    fx + sway * 0.35_f32,
                    fire_base_y - base_h * 0.48_f32 - flicker * 0.35_f32,
                ),
                Pos2::new(fx + half_w * 0.34_f32, fire_base_y),
            ];
            p.add(egui::Shape::convex_polygon(
                core_flame,
                Color32::from_rgb(255, 252, 180),
                Stroke::NONE,
            ));
        }
    }

    fn draw_block_diagram(&self, ui: &mut egui::Ui) {
        let desired_size = Vec2::new(ui.available_width(), 284.0_f32);
        let (rect, _resp) = ui.allocate_exact_size(desired_size, egui::Sense::hover());
        let p = ui.painter_at(rect);

        p.rect_filled(rect, 6.0_f32, Color32::from_rgb(18, 22, 30));
        p.rect_stroke(rect, 6.0_f32, Stroke::new(1.0_f32, Color32::from_rgb(60, 75, 95)));

        let ox = rect.min.x;
        let oy = rect.min.y;
        let w = rect.width();

        let line_stroke = Stroke::new(1.8_f32, Color32::from_rgb(175, 205, 240));
        let lead_stroke = Stroke::new(1.7_f32, Color32::from_rgb(125, 225, 255));
        let fb_stroke = Stroke::new(1.6_f32, Color32::from_rgb(240, 180, 90));
        let curve_stroke = Stroke::new(2.0_f32, Color32::from_rgb(120, 220, 255));
        let box_fill = Color32::from_rgb(28, 38, 54);
        let box_border = Stroke::new(1.6_f32, Color32::from_rgb(120, 175, 245));
        let txt_color = Color32::WHITE;
        let wire_val_color = Color32::from_rgb(110, 245, 160);

        let draw_frac_block =
            |center: Pos2, size: Vec2, num_str: &str, den_str: &str, bottom_label: &str| -> Rect {
                let r = Rect::from_center_size(center, size);
                p.rect_filled(r, 2.0_f32, box_fill);
                p.rect_stroke(r, 2.0_f32, box_border);
                let mid_y = center.y;
                p.text(
                    Pos2::new(center.x, mid_y - 8.5_f32),
                    Align2::CENTER_CENTER,
                    num_str,
                    FontId::proportional(11.5_f32),
                    txt_color,
                );
                p.line_segment(
                    [
                        Pos2::new(center.x - size.x * 0.36_f32, mid_y + 1.0_f32),
                        Pos2::new(center.x + size.x * 0.36_f32, mid_y + 1.0_f32),
                    ],
                    Stroke::new(1.2_f32, txt_color),
                );
                p.text(
                    Pos2::new(center.x, mid_y + 10.5_f32),
                    Align2::CENTER_CENTER,
                    den_str,
                    FontId::proportional(11.0_f32),
                    txt_color,
                );
                p.text(
                    Pos2::new(center.x, r.bottom() + 13.0_f32),
                    Align2::CENTER_CENTER,
                    bottom_label,
                    FontId::monospace(9.8_f32),
                    Color32::from_rgb(160, 210, 255),
                );
                r
            };

        let draw_unboxed_pct_above = |box_rect: Rect, pct_val: i64| {
            p.text(
                Pos2::new(box_rect.center().x, box_rect.top() - 11.0_f32),
                Align2::CENTER_CENTER,
                format!("{}%", pct_val),
                FontId::monospace(10.8_f32),
                Color32::from_rgb(255, 220, 120),
            );
        };

        let draw_gain_box = |center: Pos2, size: Vec2, label: &str| -> Rect {
            let r = Rect::from_center_size(center, size);
            p.rect_filled(r, 2.0_f32, box_fill);
            p.rect_stroke(r, 2.0_f32, box_border);
            p.text(
                center,
                Align2::CENTER_CENTER,
                label,
                FontId::monospace(11.5_f32),
                txt_color,
            );
            r
        };

        let draw_label_block = |center: Pos2, size: Vec2, line1: &str, line2: Option<&str>| -> Rect {
            let r = Rect::from_center_size(center, size);
            p.rect_filled(r, 3.0_f32, box_fill);
            p.rect_stroke(r, 3.0_f32, box_border);
            if let Some(sub) = line2 {
                p.text(
                    Pos2::new(center.x, center.y - 7.0_f32),
                    Align2::CENTER_CENTER,
                    line1,
                    FontId::proportional(11.5_f32),
                    txt_color,
                );
                p.text(
                    Pos2::new(center.x, center.y + 8.0_f32),
                    Align2::CENTER_CENTER,
                    sub,
                    FontId::monospace(10.5_f32),
                    Color32::from_rgb(200, 220, 245),
                );
            } else {
                p.text(
                    center,
                    Align2::CENTER_CENTER,
                    line1,
                    FontId::proportional(11.0_f32),
                    txt_color,
                );
            }
            r
        };

        let draw_pos_limit_box = |center: Pos2, size: Vec2| -> Rect {
            let r = Rect::from_center_size(center, size);
            p.rect_filled(r, 2.0_f32, box_fill);
            p.rect_stroke(r, 2.0_f32, box_border);

            let p_flat_start = Pos2::new(center.x - size.x * 0.36_f32, center.y + size.y * 0.28_f32);
            let p_knee = Pos2::new(center.x - size.x * 0.04_f32, center.y + size.y * 0.28_f32);
            let p_slope_end = Pos2::new(center.x + size.x * 0.34_f32, center.y - size.y * 0.32_f32);
            p.line_segment([p_flat_start, p_knee], curve_stroke);
            p.line_segment([p_knee, p_slope_end], curve_stroke);

            p.text(
                Pos2::new(center.x, r.bottom() + 13.0_f32),
                Align2::CENTER_CENTER,
                "+VE LIMIT",
                FontId::monospace(9.8_f32),
                Color32::from_rgb(160, 210, 255),
            );
            r
        };

        let draw_arrow = |from: Pos2, to: Pos2, stroke: Stroke| {
            p.line_segment([from, to], stroke);
            let dir = (to - from).normalized();
            let perp = Vec2::new(-dir.y, dir.x);
            let p1 = to - dir * 7.0_f32 + perp * 4.0_f32;
            let p2 = to - dir * 7.0_f32 - perp * 4.0_f32;
            p.line_segment([to, p1], stroke);
            p.line_segment([to, p2], stroke);
        };

        let draw_wire_num = |pos: Pos2, val: i64, col: Color32| {
            p.text(
                pos,
                Align2::CENTER_BOTTOM,
                format!("{}", val),
                FontId::monospace(11.0_f32),
                col,
            );
        };

        let draw_unboxed_tp = |pos: Pos2, tag: &str, col: Color32| {
            p.text(pos, Align2::CENTER_CENTER, tag, FontId::monospace(10.2_f32), col);
        };

        let k1_safe: i64 = self.params.k1.clamp(1, 100);

        let lag_y = oy + 46.0_f32;
        let lead_y = oy + 116.0_f32;
        let bot_y = oy + 226.0_f32;

        let x_ref = ox + w * 0.040_f32;
        let x_sum1 = ox + w * 0.115_f32;
        let x_lim = ox + w * 0.200_f32;
        let x_k1 = ox + w * 0.292_f32;
        let x_branch = ox + w * 0.358_f32;
        let x_t1_t2 = ox + w * 0.458_f32;
        let x_lead_sum = ox + w * 0.602_f32;
        let x_par_sum = ox + w * 0.688_f32;
        let x_t3 = ox + w * 0.798_f32;
        let x_out = ox + w * 0.955_f32;

        let (
            disp_ref,
            disp_err,
            disp_lim,
            disp_fwd,
            disp_t1,
            disp_t2,
            disp_lead,
            disp_out3,
            disp_speed,
            disp_torque,
            disp_k3,
            disp_k2,
            disp_fb,
            disp_out,
        ) = match self.active_page {
            PlotPage::Plot1LiveResponse => (
                self.ref_input,
                self.sum_err,
                self.pos_lim_wire,
                self.k1_fwd_wire,
                self.t1_wire,
                self.t2_lag_wire,
                self.lead_diff_wire,
                self.out3_wire,
                self.speed_wire,
                self.torque_wire,
                self.k3_wire,
                self.k2_wire,
                self.fb_sum_wire,
                self.output_pct,
            ),
            PlotPage::Plot2SingleStepDetail => {
                let k4_safe: i64 = self.params.k4_speed_div.clamp(1, 40);
                let k5_safe: i64 = self.params.k5_torque_div.clamp(1, 40);
                let fb_sum_div: i64 = (self.params.k2_torque.max(1) + self.params.k3_speed.max(1)).max(1);
                let k3_w: i64 = self.p2_speed_wire.saturating_mul(self.params.k3_speed.max(1)) / k4_safe;
                let k2_w: i64 = self.p2_torque_wire.saturating_mul(self.params.k2_torque.max(1)) / k5_safe;
                let fb_w: i64 = (k3_w + k2_w) / fb_sum_div;
                let err_w: i64 = self.p2_ref_input - fb_w;
                let lim_w: i64 = if err_w > 0 { err_w } else { 0 };
                let fwd_w: i64 = lim_w.saturating_mul(k1_safe);
                let lead_w: i64 = fwd_w - self.p2_t2_lag_wire;
                (
                    self.p2_ref_input,
                    err_w,
                    lim_w,
                    fwd_w,
                    self.p2_t1_wire,
                    self.p2_t2_lag_wire,
                    lead_w,
                    self.p2_out3_wire,
                    self.p2_speed_wire,
                    self.p2_torque_wire,
                    k3_w,
                    k2_w,
                    fb_w,
                    self.tp_c_main_out_pct,
                )
            }
            PlotPage::Plot3Fast1msDetail => (
                self.p3_ref_input,
                self.p3_sum_err,
                self.p3_pos_lim_wire,
                self.p3_k1_fwd_wire,
                self.p3_t1_wire,
                self.p3_t2_lag_wire,
                self.p3_lead_diff_wire,
                self.p3_out3_wire,
                self.p3_speed_wire,
                self.p3_torque_wire,
                self.p3_k3_wire,
                self.p3_k2_wire,
                self.p3_fb_sum_wire,
                self.p3_tp_c_main_out_pct,
            ),
        };

        p.text(
            Pos2::new(x_ref, lag_y - 24.0_f32),
            Align2::CENTER_CENTER,
            "STEP IN\nSET POINT",
            FontId::proportional(10.5_f32),
            txt_color,
        );
        draw_wire_num(
            Pos2::new((x_ref + x_sum1) * 0.5_f32 + 6.0_f32, lag_y - 3.0_f32),
            disp_ref,
            wire_val_color,
        );

        p.circle_filled(Pos2::new(x_sum1, lag_y), 13.0_f32, box_fill);
        p.circle_stroke(Pos2::new(x_sum1, lag_y), 13.0_f32, box_border);
        p.text(
            Pos2::new(x_sum1, lag_y),
            Align2::CENTER_CENTER,
            "Σ",
            FontId::proportional(14.0_f32),
            txt_color,
        );
        p.text(
            Pos2::new(x_sum1 - 17.0_f32, lag_y - 11.0_f32),
            Align2::CENTER_CENTER,
            "+",
            FontId::monospace(12.0_f32),
            txt_color,
        );
        p.text(
            Pos2::new(x_sum1 - 11.0_f32, lag_y + 17.0_f32),
            Align2::CENTER_CENTER,
            "-",
            FontId::monospace(12.0_f32),
            txt_color,
        );

        draw_arrow(
            Pos2::new(x_ref + 20.0_f32, lag_y),
            Pos2::new(x_sum1 - 14.0_f32, lag_y),
            line_stroke,
        );

        let b_lim = draw_pos_limit_box(Pos2::new(x_lim, lag_y), Vec2::new(62.0_f32, 42.0_f32));
        let b_k1 = draw_gain_box(
            Pos2::new(x_k1, lag_y),
            Vec2::new(72.0_f32, 42.0_f32),
            &format!("K1 = {}", self.params.k1),
        );

        draw_arrow(
            Pos2::new(x_sum1 + 14.0_f32, lag_y),
            Pos2::new(b_lim.min.x - 2.0_f32, lag_y),
            line_stroke,
        );
        draw_wire_num(
            Pos2::new((x_sum1 + 14.0_f32 + b_lim.min.x) * 0.5_f32, lag_y - 3.0_f32),
            disp_err,
            wire_val_color,
        );

        draw_arrow(
            Pos2::new(b_lim.max.x, lag_y),
            Pos2::new(b_k1.min.x - 2.0_f32, lag_y),
            line_stroke,
        );
        draw_wire_num(
            Pos2::new((b_lim.max.x + b_k1.min.x) * 0.5_f32, lag_y - 3.0_f32),
            disp_lim,
            wire_val_color,
        );

        p.line_segment(
            [Pos2::new(b_k1.max.x, lag_y), Pos2::new(x_branch, lag_y)],
            line_stroke,
        );
        p.circle_filled(
            Pos2::new(x_branch, lag_y),
            3.5_f32,
            Color32::from_rgb(125, 225, 255),
        );
        draw_wire_num(
            Pos2::new((b_k1.max.x + x_branch) * 0.5_f32, lag_y - 3.0_f32),
            disp_fwd,
            wire_val_color,
        );

        let b_t1 = draw_frac_block(
            Pos2::new(x_t1_t2, lag_y),
            Vec2::new(88.0_f32, 42.0_f32),
            "1",
            "1 + s T1",
            &format!("LAG T1 = {}", self.params.t1_lag.max(2)),
        );
        draw_unboxed_pct_above(b_t1, Self::lag_stage_pct(disp_t1, k1_safe));
        draw_arrow(
            Pos2::new(x_branch, lag_y),
            Pos2::new(b_t1.min.x - 2.0_f32, lag_y),
            line_stroke,
        );

        p.line_segment(
            [Pos2::new(x_branch, lag_y), Pos2::new(x_branch, lead_y)],
            lead_stroke,
        );
        let b_t2 = draw_frac_block(
            Pos2::new(x_t1_t2, lead_y),
            Vec2::new(88.0_f32, 42.0_f32),
            "1",
            "1 + s T2",
            &format!("LEAD T2 = {}", self.params.t2_lead_lag.max(2)),
        );
        p.text(
            Pos2::new(b_t2.max.x + 22.0_f32, lead_y - 16.0_f32),
            Align2::CENTER_CENTER,
            format!("{}%", Self::lag_stage_pct(disp_t2, k1_safe)),
            FontId::monospace(10.8_f32),
            Color32::from_rgb(255, 220, 120),
        );
        draw_arrow(
            Pos2::new(x_branch, lead_y),
            Pos2::new(b_t2.min.x - 2.0_f32, lead_y),
            lead_stroke,
        );

        p.circle_filled(Pos2::new(x_lead_sum, lead_y), 12.0_f32, box_fill);
        p.circle_stroke(Pos2::new(x_lead_sum, lead_y), 12.0_f32, lead_stroke);
        p.text(
            Pos2::new(x_lead_sum, lead_y),
            Align2::CENTER_CENTER,
            "Σ",
            FontId::proportional(13.5_f32),
            txt_color,
        );
        p.text(
            Pos2::new(x_lead_sum - 16.0_f32, lead_y - 10.0_f32),
            Align2::CENTER_CENTER,
            "-",
            FontId::monospace(12.0_f32),
            txt_color,
        );
        p.text(
            Pos2::new(x_lead_sum - 10.0_f32, lead_y + 16.0_f32),
            Align2::CENTER_CENTER,
            "+",
            FontId::monospace(12.0_f32),
            txt_color,
        );

        let t2_to_sum_x1 = b_t2.max.x;
        let t2_to_sum_x2 = x_lead_sum - 12.0_f32;
        let lead_in_align_x = x_lead_sum - 48.0_f32;
        draw_arrow(
            Pos2::new(t2_to_sum_x1, lead_y),
            Pos2::new(t2_to_sum_x2, lead_y),
            lead_stroke,
        );
        p.text(
            Pos2::new(lead_in_align_x, lead_y - 4.0_f32),
            Align2::CENTER_BOTTOM,
            format!("{}", disp_t2),
            FontId::monospace(11.0_f32),
            wire_val_color,
        );

        let lead_feed_y = b_t2.bottom() + 27.0_f32;
        p.circle_filled(
            Pos2::new(x_branch, lead_y),
            3.0_f32,
            Color32::from_rgb(125, 225, 255),
        );
        p.line_segment(
            [Pos2::new(x_branch, lead_y), Pos2::new(x_branch, lead_feed_y)],
            lead_stroke,
        );
        p.line_segment(
            [
                Pos2::new(x_branch, lead_feed_y),
                Pos2::new(x_lead_sum, lead_feed_y),
            ],
            lead_stroke,
        );
        draw_arrow(
            Pos2::new(x_lead_sum, lead_feed_y),
            Pos2::new(x_lead_sum, lead_y + 13.0_f32),
            lead_stroke,
        );
        p.text(
            Pos2::new(lead_in_align_x, lead_feed_y - 3.0_f32),
            Align2::CENTER_BOTTOM,
            format!("{}", disp_fwd),
            FontId::monospace(11.0_f32),
            Color32::from_rgb(180, 210, 245),
        );

        p.circle_filled(Pos2::new(x_par_sum, lag_y), 13.0_f32, box_fill);
        p.circle_stroke(Pos2::new(x_par_sum, lag_y), 13.0_f32, box_border);
        p.text(
            Pos2::new(x_par_sum, lag_y),
            Align2::CENTER_CENTER,
            "Σ",
            FontId::proportional(14.0_f32),
            txt_color,
        );
        p.text(
            Pos2::new(x_par_sum - 17.0_f32, lag_y - 11.0_f32),
            Align2::CENTER_CENTER,
            "+",
            FontId::monospace(12.5_f32),
            txt_color,
        );
        p.text(
            Pos2::new(x_par_sum - 11.0_f32, lag_y + 17.0_f32),
            Align2::CENTER_CENTER,
            "+",
            FontId::monospace(12.5_f32),
            txt_color,
        );

        draw_arrow(
            Pos2::new(b_t1.max.x, lag_y),
            Pos2::new(x_par_sum - 14.0_f32, lag_y),
            line_stroke,
        );
        draw_wire_num(
            Pos2::new((b_t1.max.x + x_par_sum - 14.0_f32) * 0.5_f32, lag_y - 3.0_f32),
            disp_t1,
            wire_val_color,
        );
        draw_unboxed_tp(
            Pos2::new((b_t1.max.x + x_par_sum - 14.0_f32) * 0.5_f32, lag_y + 15.0_f32),
            "TP-A (Lag)",
            Color32::from_rgb(110, 195, 255),
        );

        let lead_term_mid_x = (x_lead_sum + 12.0_f32 + x_par_sum) * 0.5_f32;
        p.line_segment(
            [
                Pos2::new(x_lead_sum + 12.0_f32, lead_y),
                Pos2::new(x_par_sum, lead_y),
            ],
            lead_stroke,
        );
        draw_arrow(
            Pos2::new(x_par_sum, lead_y),
            Pos2::new(x_par_sum, lag_y + 14.0_f32),
            lead_stroke,
        );
        draw_wire_num(
            Pos2::new(lead_term_mid_x, lead_y - 3.0_f32),
            disp_lead,
            wire_val_color,
        );
        draw_unboxed_tp(
            Pos2::new(lead_term_mid_x, lead_y + 14.0_f32),
            "TP-B (Lead)",
            Color32::from_rgb(255, 205, 90),
        );

        let b_t3 = draw_frac_block(
            Pos2::new(x_t3, lag_y),
            Vec2::new(92.0_f32, 42.0_f32),
            "1",
            "1 + s Tm",
            &format!("Tm = {}", self.params.t3_plant.max(2)),
        );
        draw_unboxed_pct_above(b_t3, Self::lag_stage_pct(disp_out * k1_safe, k1_safe));

        let out3_mid_x = (x_par_sum + 14.0_f32 + b_t3.min.x) * 0.5_f32;
        draw_arrow(
            Pos2::new(x_par_sum + 14.0_f32, lag_y),
            Pos2::new(b_t3.min.x - 2.0_f32, lag_y),
            line_stroke,
        );
        draw_wire_num(
            Pos2::new(out3_mid_x, lag_y - 3.0_f32),
            disp_out3,
            wire_val_color,
        );
        draw_unboxed_tp(
            Pos2::new(out3_mid_x, lag_y + 22.0_f32),
            "out3",
            Color32::from_rgb(180, 210, 245),
        );

        let out_mid_x = (b_t3.max.x + x_out - 18.0_f32) * 0.5_f32;
        draw_arrow(
            Pos2::new(b_t3.max.x, lag_y),
            Pos2::new(x_out - 18.0_f32, lag_y),
            line_stroke,
        );
        draw_wire_num(
            Pos2::new(out_mid_x, lag_y - 3.0_f32),
            disp_out,
            Color32::from_rgb(255, 110, 110),
        );
        draw_unboxed_tp(
            Pos2::new(out_mid_x, lag_y + 22.0_f32),
            "TP-C",
            Color32::from_rgb(255, 110, 110),
        );

        p.text(
            Pos2::new(x_out, lag_y - 18.0_f32),
            Align2::CENTER_CENTER,
            "OUTPUT",
            FontId::proportional(11.5_f32),
            Color32::from_rgb(255, 130, 130),
        );

        let x_gear = x_t3 - 10.0_f32;
        let b_gear = draw_label_block(
            Pos2::new(x_gear, bot_y),
            Vec2::new(136.0_f32, 42.0_f32),
            &format!("AUTO GEAR {}", self.params.road_case.gear_number()),
            Some(self.params.road_case.short_label()),
        );
        let fb_tap_x = b_gear.max.x + 24.0_f32;
        p.circle_filled(Pos2::new(fb_tap_x, lag_y), 3.2_f32, Color32::from_rgb(240, 180, 90));
        p.line_segment([Pos2::new(fb_tap_x, lag_y), Pos2::new(fb_tap_x, bot_y)], fb_stroke);
        draw_arrow(
            Pos2::new(fb_tap_x, bot_y),
            Pos2::new(b_gear.max.x + 2.0_f32, bot_y),
            fb_stroke,
        );

        let b_k3 = draw_label_block(
            Pos2::new(x_t1_t2, bot_y - 22.0_f32),
            Vec2::new(124.0_f32, 28.0_f32),
            &format!("SPEED K3/K4 = {}/{}", self.params.k3_speed, self.params.k4_speed_div),
            None,
        );
        let b_k2 = draw_label_block(
            Pos2::new(x_t1_t2, bot_y + 22.0_f32),
            Vec2::new(124.0_f32, 28.0_f32),
            &format!("TORQUE K2/K5 = {}/{}", self.params.k2_torque, self.params.k5_torque_div),
            None,
        );

        let gear_out_x = b_gear.min.x - 16.0_f32;
        p.line_segment(
            [
                Pos2::new(b_gear.min.x, bot_y - 10.0_f32),
                Pos2::new(gear_out_x, bot_y - 22.0_f32),
            ],
            fb_stroke,
        );
        draw_arrow(
            Pos2::new(gear_out_x, bot_y - 22.0_f32),
            Pos2::new(b_k3.max.x + 2.0_f32, bot_y - 22.0_f32),
            fb_stroke,
        );
        draw_wire_num(
            Pos2::new((gear_out_x + b_k3.max.x) * 0.5_f32, bot_y - 24.0_f32),
            disp_speed,
            wire_val_color,
        );

        p.line_segment(
            [
                Pos2::new(b_gear.min.x, bot_y + 10.0_f32),
                Pos2::new(gear_out_x, bot_y + 22.0_f32),
            ],
            fb_stroke,
        );
        draw_arrow(
            Pos2::new(gear_out_x, bot_y + 22.0_f32),
            Pos2::new(b_k2.max.x + 2.0_f32, bot_y + 22.0_f32),
            fb_stroke,
        );
        draw_wire_num(
            Pos2::new((gear_out_x + b_k2.max.x) * 0.5_f32, bot_y + 20.0_f32),
            disp_torque,
            wire_val_color,
        );

        let x_fb_sum = x_lim;
        p.circle_filled(Pos2::new(x_fb_sum, bot_y), 13.0_f32, box_fill);
        p.circle_stroke(Pos2::new(x_fb_sum, bot_y), 13.0_f32, fb_stroke);
        p.text(
            Pos2::new(x_fb_sum, bot_y),
            Align2::CENTER_CENTER,
            "Σ",
            FontId::proportional(13.0_f32),
            txt_color,
        );
        p.text(
            Pos2::new(x_fb_sum + 15.0_f32, bot_y - 14.0_f32),
            Align2::CENTER_CENTER,
            "+",
            FontId::monospace(12.5_f32),
            txt_color,
        );
        p.text(
            Pos2::new(x_fb_sum + 15.0_f32, bot_y + 14.0_f32),
            Align2::CENTER_CENTER,
            "+",
            FontId::monospace(12.5_f32),
            txt_color,
        );

        p.line_segment(
            [
                Pos2::new(b_k3.min.x, bot_y - 22.0_f32),
                Pos2::new(x_fb_sum, bot_y - 22.0_f32),
            ],
            fb_stroke,
        );
        draw_arrow(
            Pos2::new(x_fb_sum, bot_y - 22.0_f32),
            Pos2::new(x_fb_sum, bot_y - 14.0_f32),
            fb_stroke,
        );
        draw_wire_num(
            Pos2::new((b_k3.min.x + x_fb_sum) * 0.5_f32, bot_y - 24.0_f32),
            disp_k3,
            wire_val_color,
        );

        p.line_segment(
            [
                Pos2::new(b_k2.min.x, bot_y + 22.0_f32),
                Pos2::new(x_fb_sum, bot_y + 22.0_f32),
            ],
            fb_stroke,
        );
        draw_arrow(
            Pos2::new(x_fb_sum, bot_y + 22.0_f32),
            Pos2::new(x_fb_sum, bot_y + 14.0_f32),
            fb_stroke,
        );
        draw_wire_num(
            Pos2::new((b_k2.min.x + x_fb_sum) * 0.5_f32, bot_y + 20.0_f32),
            disp_k2,
            wire_val_color,
        );

        p.line_segment(
            [
                Pos2::new(x_fb_sum - 13.0_f32, bot_y),
                Pos2::new(x_sum1, bot_y),
            ],
            fb_stroke,
        );
        draw_arrow(
            Pos2::new(x_sum1, bot_y),
            Pos2::new(x_sum1, lag_y + 14.0_f32),
            fb_stroke,
        );
        draw_wire_num(
            Pos2::new((x_fb_sum - 13.0_f32 + x_sum1) * 0.5_f32, bot_y - 3.0_f32),
            disp_fb,
            wire_val_color,
        );
    }

    fn draw_3d_downing_street_button(&self, ui: &mut egui::Ui) -> bool {
        let btn_w = 268.0_f32;
        let btn_h = 74.0_f32;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(btn_w, btn_h), egui::Sense::click());
        let p = ui.painter_at(rect);

        let pressed = resp.is_pointer_button_down_on() || self.show_arthur_fullscreen;
        let hovered = resp.hovered();

        let base_rect = rect.translate(Vec2::new(0.0_f32, 6.0_f32));
        p.rect_filled(base_rect, 11.0_f32, Color32::from_rgb(6, 12, 28));
        p.rect_stroke(
            base_rect,
            11.0_f32,
            Stroke::new(1.5_f32, Color32::from_rgb(45, 75, 130)),
        );

        let face_rect = if pressed {
            rect.translate(Vec2::new(0.0_f32, 4.0_f32))
        } else {
            rect
        };

        let clip_p = p.with_clip_rect(face_rect);
        let navy = Color32::from_rgb(1, 33, 105);
        let white = Color32::WHITE;
        let crimson = Color32::from_rgb(200, 16, 46);

        let label_band_h = 22.0_f32;
        let flag_rect = Rect::from_min_max(
            face_rect.min,
            Pos2::new(
                face_rect.max.x,
                (face_rect.max.y - label_band_h).max(face_rect.min.y + 16.0_f32),
            ),
        );
        let label_rect = Rect::from_min_max(
            Pos2::new(face_rect.min.x, flag_rect.max.y),
            face_rect.max,
        );

        let flag_p = clip_p.with_clip_rect(flag_rect);
        let fx0 = flag_rect.min.x;
        let fy0 = flag_rect.min.y;
        let fx1 = flag_rect.max.x;
        let fy1 = flag_rect.max.y;
        let fcx = flag_rect.center().x;
        let fcy = flag_rect.center().y;

        flag_p.rect_filled(flag_rect, 0.0_f32, navy);

        flag_p.line_segment([Pos2::new(fx0, fy0), Pos2::new(fx1, fy1)], Stroke::new(10.0_f32, white));
        flag_p.line_segment([Pos2::new(fx1, fy0), Pos2::new(fx0, fy1)], Stroke::new(10.0_f32, white));
        flag_p.line_segment([Pos2::new(fx0, fy0), Pos2::new(fx1, fy1)], Stroke::new(4.5_f32, crimson));
        flag_p.line_segment([Pos2::new(fx1, fy0), Pos2::new(fx0, fy1)], Stroke::new(4.5_f32, crimson));

        flag_p.line_segment([Pos2::new(fcx, fy0), Pos2::new(fcx, fy1)], Stroke::new(15.0_f32, white));
        flag_p.line_segment([Pos2::new(fx0, fcy), Pos2::new(fx1, fcy)], Stroke::new(15.0_f32, white));
        flag_p.line_segment([Pos2::new(fcx, fy0), Pos2::new(fcx, fy1)], Stroke::new(9.0_f32, crimson));
        flag_p.line_segment([Pos2::new(fx0, fcy), Pos2::new(fx1, fcy)], Stroke::new(9.0_f32, crimson));

        clip_p.rect_filled(label_rect, 0.0_f32, Color32::from_rgb(12, 18, 32));
        clip_p.line_segment(
            [
                Pos2::new(face_rect.min.x, label_rect.min.y),
                Pos2::new(face_rect.max.x, label_rect.min.y),
            ],
            Stroke::new(2.0_f32, Color32::from_rgb(245, 250, 255)),
        );

        p.line_segment(
            [
                Pos2::new(face_rect.min.x + 8.0_f32, face_rect.min.y + 1.5_f32),
                Pos2::new(face_rect.max.x - 8.0_f32, face_rect.min.y + 1.5_f32),
            ],
            Stroke::new(2.5_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 165)),
        );
        p.rect_stroke(
            face_rect,
            11.0_f32,
            Stroke::new(
                2.5_f32,
                if hovered {
                    Color32::from_rgb(255, 235, 120)
                } else {
                    Color32::from_rgb(225, 240, 255)
                },
            ),
        );

        p.text(
            label_rect.center(),
            Align2::CENTER_CENTER,
            "10 Downing Street",
            FontId::proportional(13.5_f32),
            Color32::WHITE,
        );

        resp.clicked()
    }

    fn draw_dispatch_text_button(&self, ui: &mut egui::Ui) -> bool {
        let btn_w = 220.0_f32;
        let btn_h = 74.0_f32;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(btn_w, btn_h), egui::Sense::click());
        let p = ui.painter_at(rect);

        let pressed = resp.is_pointer_button_down_on() || self.show_downing_street_dispatch;
        let hovered = resp.hovered();

        let base_rect = rect.translate(Vec2::new(0.0_f32, 6.0_f32));
        p.rect_filled(base_rect, 11.0_f32, Color32::from_rgb(6, 12, 28));
        p.rect_stroke(
            base_rect,
            11.0_f32,
            Stroke::new(1.5_f32, Color32::from_rgb(45, 75, 130)),
        );

        let face_rect = if pressed {
            rect.translate(Vec2::new(0.0_f32, 4.0_f32))
        } else {
            rect
        };

        let fill = if pressed {
            Color32::from_rgb(28, 72, 122)
        } else if hovered {
            Color32::from_rgb(38, 86, 142)
        } else {
            Color32::from_rgb(24, 52, 88)
        };

        p.rect_filled(face_rect, 11.0_f32, fill);
        p.line_segment(
            [
                Pos2::new(face_rect.min.x + 8.0_f32, face_rect.min.y + 1.5_f32),
                Pos2::new(face_rect.max.x - 8.0_f32, face_rect.min.y + 1.5_f32),
            ],
            Stroke::new(2.5_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 165)),
        );
        p.rect_stroke(
            face_rect,
            11.0_f32,
            Stroke::new(
                2.5_f32,
                if hovered {
                    Color32::from_rgb(255, 235, 120)
                } else {
                    Color32::from_rgb(125, 215, 255)
                },
            ),
        );

        p.text(
            face_rect.center(),
            Align2::CENTER_CENTER,
            "Downing Street Dispatch",
            FontId::proportional(13.5_f32),
            Color32::WHITE,
        );

        resp.clicked()
    }
    fn draw_angelic_exit_button(&self, ui: &mut egui::Ui) -> bool {
        let btn_w = 220.0_f32;
        let btn_h = 74.0_f32;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(btn_w, btn_h), egui::Sense::click());
        let p = ui.painter_at(rect.expand(10.0_f32));

        let pressed = resp.is_pointer_button_down_on() || resp.clicked();
        let hovered = resp.hovered();

        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let center = rect.center();
        let press_dy = if pressed { 4.0_f32 } else { 0.0_f32 };
        let face_rect = rect.translate(Vec2::new(0.0_f32, press_dy));
        let face_c = face_rect.center();

        let aura_alpha = if hovered { 56_u8 } else { 34_u8 };
        p.rect_filled(
            rect.expand(5.0_f32),
            14.0_f32,
            Color32::from_rgba_unmultiplied(255, 208, 96, aura_alpha),
        );
        for i in 0..8 {
            let ang = (i as f32 / 8.0_f32) * std::f32::consts::TAU + std::f32::consts::FRAC_PI_8;
            let r_in = btn_h * 0.36_f32;
            let r_out = btn_h * 0.58_f32;
            p.line_segment(
                [
                    Pos2::new(center.x + r_in * ang.cos() * 1.65_f32, center.y + r_in * ang.sin()),
                    Pos2::new(center.x + r_out * ang.cos() * 1.65_f32, center.y + r_out * ang.sin()),
                ],
                Stroke::new(1.35_f32, Color32::from_rgba_unmultiplied(255, 220, 118, 135)),
            );
        }

        let shadow_rect = rect.translate(Vec2::new(4.0_f32, 8.0_f32));
        p.rect_filled(
            shadow_rect,
            11.0_f32,
            Color32::from_rgba_unmultiplied(0, 0, 0, 165),
        );

        for step in (1..=5).rev() {
            let s = step as f32;
            let step_rect = rect.translate(Vec2::new(0.0_f32, s * 1.2_f32));
            let r_col = (72_u8).saturating_sub((step as u8) * 8);
            p.rect_filled(
                step_rect,
                11.0_f32,
                Color32::from_rgb(r_col, 14, 22),
            );
        }

        let fill = if pressed {
            Color32::from_rgb(148, 20, 34)
        } else if hovered {
            Color32::from_rgb(126, 16, 30)
        } else {
            Color32::from_rgb(92, 12, 24)
        };
        let gold_bright = Color32::from_rgb(255, 216, 104);
        let gold_antique = Color32::from_rgb(212, 158, 62);
        let ivory = Color32::from_rgb(255, 251, 236);

        p.rect_filled(face_rect, 11.0_f32, fill);

        p.line_segment(
            [
                Pos2::new(face_rect.min.x + 10.0_f32, face_rect.min.y + 1.5_f32),
                Pos2::new(face_rect.max.x - 10.0_f32, face_rect.min.y + 1.5_f32),
            ],
            Stroke::new(2.2_f32, Color32::from_rgba_unmultiplied(255, 238, 175, 185)),
        );

        p.rect_stroke(
            face_rect,
            11.0_f32,
            Stroke::new(
                2.5_f32,
                if hovered {
                    Color32::from_rgb(255, 236, 140)
                } else {
                    gold_bright
                },
            ),
        );
        p.rect_stroke(
            face_rect.shrink(4.0_f32),
            8.0_f32,
            Stroke::new(1.0_f32, gold_antique),
        );

        let draw_star = |pt: Pos2, rad: f32| {
            let pts = vec![
                Pos2::new(pt.x, pt.y - rad * 1.45_f32),
                Pos2::new(pt.x + rad * 0.42_f32, pt.y - rad * 0.42_f32),
                Pos2::new(pt.x + rad * 1.45_f32, pt.y),
                Pos2::new(pt.x + rad * 0.42_f32, pt.y + rad * 0.42_f32),
                Pos2::new(pt.x, pt.y + rad * 1.45_f32),
                Pos2::new(pt.x - rad * 0.42_f32, pt.y + rad * 0.42_f32),
                Pos2::new(pt.x - rad * 1.45_f32, pt.y),
                Pos2::new(pt.x - rad * 0.42_f32, pt.y - rad * 0.42_f32),
            ];
            p.add(egui::Shape::convex_polygon(pts, gold_bright, Stroke::NONE));
        };

        let star_dx = 52.0_f32;
        let star_r = 6.5_f32;
        draw_star(Pos2::new(face_c.x - star_dx, face_c.y), star_r);
        draw_star(Pos2::new(face_c.x + star_dx, face_c.y), star_r);

        p.text(
            face_c,
            Align2::CENTER_CENTER,
            "EXIT",
            FontId::monospace(18.0_f32),
            ivory,
        );

        resp.clicked()
    }

    fn apply_panel_visuals(&self, ui: &mut egui::Ui) {
        let style = ui.style_mut();
        style.visuals.extreme_bg_color = Color32::from_rgb(16, 24, 38);
        style.visuals.selection.bg_fill = Color32::from_rgb(38, 130, 215);
        style.visuals.selection.stroke = Stroke::new(1.5_f32, Color32::from_rgb(125, 225, 255));

        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(36, 52, 76);
        style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.2_f32, Color32::from_rgb(90, 155, 225));
        style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.8_f32, Color32::from_rgb(110, 235, 175));

        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(48, 74, 108);
        style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.6_f32, Color32::from_rgb(130, 225, 255));
        style.visuals.widgets.hovered.fg_stroke = Stroke::new(2.2_f32, Color32::from_rgb(255, 215, 110));

        style.visuals.widgets.active.bg_fill = Color32::from_rgb(30, 120, 200);
        style.visuals.widgets.active.bg_stroke = Stroke::new(2.0_f32, Color32::from_rgb(255, 215, 110));
        style.visuals.widgets.active.fg_stroke = Stroke::new(2.4_f32, Color32::WHITE);
    }
}

fn apply_dark_theme(ctx: &egui::Context) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static APPLIED: AtomicBool = AtomicBool::new(false);
    if APPLIED.swap(true, Ordering::Relaxed) {
        return;
    }

    let mut visuals = egui::Visuals::dark();

    visuals.window_fill = egui::Color32::from_rgb(15, 23, 42);       // #0F172A
    visuals.panel_fill = egui::Color32::from_rgb(17, 24, 39);        // #111827
    visuals.extreme_bg_color = egui::Color32::from_rgb(11, 16, 27);  // #0B101B
    visuals.faint_bg_color = egui::Color32::from_rgb(30, 41, 59);    // #1E293B

    visuals.override_text_color = Some(egui::Color32::from_rgb(241, 245, 249)); // #F1F5F9
    visuals.hyperlink_color = egui::Color32::from_rgb(56, 189, 248);            // #38BDF8

    visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(30, 41, 59);
    visuals.widgets.noninteractive.fg_stroke =
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(203, 213, 225)); // #CBD5E1
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(30, 41, 59);
    visuals.widgets.inactive.fg_stroke =
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(226, 232, 240)); // #E2E8F0
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(51, 65, 85);
    visuals.widgets.active.bg_fill = egui::Color32::from_rgb(14, 116, 144); // #0E7490
    visuals.selection.bg_fill = egui::Color32::from_rgb(14, 116, 144);

    ctx.set_visuals(visuals);
}

impl eframe::App for NatskaIntPidApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // if !self.theme_applied {
        //     apply_dark_theme(ctx);
        //     self.theme_applied = true;
        // }
        apply_dark_theme(ctx);

        let now_sec = ctx.input(|i| i.time) as f32;
        //let anim_phase = (self.tick_count as f32) * 0.22_f32 + now_sec * 4.5_f32;
        let anim_phase = (self.tick_count as f32) * 0.05_f32 + now_sec * 1.2_f32;
        let dt_ms = (ctx.input(|i| i.unstable_dt).max(0.004_f32) * 1000.0_f32).min(100.0_f32) as f64;
        if !self.paused {
            match self.active_page {
                PlotPage::Plot1LiveResponse => {
                    for _ in 0..self.params.ticks_per_frame {
                        self.step_integer_loop();
                    }
                }
                PlotPage::Plot2SingleStepDetail => {
                    for _ in 0..self.params.ticks_per_frame {
                        self.step_integer_loop();
                        self.step_single_step_page();
                    }
                }
                PlotPage::Plot3Fast1msDetail => {
                    for _ in 0..self.params.ticks_per_frame {
                        self.step_integer_loop();
                    }
                    let ms_per_tick =
                        (2800.0_f64 / (self.params.ticks_per_frame.max(1) as f64)).max(280.0_f64);
                    self.page3_accum_ms += dt_ms;
                    while self.page3_accum_ms >= ms_per_tick && self.page3_tick < PLOT3_MAX_TICKS {
                        self.page3_accum_ms -= ms_per_tick;
                        self.step_page3_1ms();
                    }
                }
            }
            ctx.request_repaint();
        }

        egui::SidePanel::left("tuning_panel")
            .min_width(325.0_f32)
            .show(ctx, |ui| {
                self.apply_panel_visuals(ui);

                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.heading("Natska Industrial Control Tuning");
                    ui.label("Signed Integer Arithmetic (i64, T > 1, K > 0)");
                    ui.separator();

                    ui.horizontal_wrapped(|ui| {
                        if ui.button(if self.paused { "Resume" } else { "Pause" }).clicked() {
                            self.paused = !self.paused;
                        }
                        if ui.button("Default Tuning").clicked() {
                            self.apply_default_tuning();
                        }
                        if ui.button("ML Auto Tune").clicked() {
                            self.run_ml_auto_tune();
                        }
                        if ui.button("Add Disturbance").clicked() {
                            self.disturbance_ticks = 6;
                        }
                    });

                    if self.ml_tuner.iters_run > 0 {
                        ui.colored_label(
                            Color32::from_rgb(110, 245, 160),
                            format!(
                                "ML Tuned (T1>=4,T2>=2,K1>0 only | K2..5 & Tm={} kept): loss={} | evals={}",
                                self.params.t3_plant.max(2),
                                self.ml_tuner.last_loss,
                                self.ml_tuner.iters_run
                            ),
                        );
                    }

                    ui.add_space(4.0_f32);
                    ui.checkbox(&mut self.params.auto_staircase, "Auto Staircase (25%→100%→0%)");
                    if self.params.auto_staircase {
                        ui.add(egui::Slider::new(&mut self.params.step_period, 40..=400).text("Step Interval (ticks)"));
                    } else {
                        ui.horizontal(|ui| {
                            if ui.button("Step -25%").clicked() {
                                self.params.manual_step_pct = (self.params.manual_step_pct - 25).max(0);
                            }
                            if ui.button("Step +25%").clicked() {
                                self.params.manual_step_pct = (self.params.manual_step_pct + 25).min(100);
                            }
                            ui.label(format!("Setpoint: {}%", self.params.manual_step_pct));
                        });
                        ui.add(egui::Slider::new(&mut self.params.manual_step_pct, 0..=100).text("Manual Setpoint (%)"));
                    }

                    ui.separator();
                    ui.colored_label(
                        Color32::from_rgb(255, 210, 115),
                        "Road Load & Auto Gearbox Selector",
                    );
                    egui::Frame::none()
                        .fill(Color32::from_rgb(26, 44, 68))
                        .stroke(Stroke::new(1.4_f32, Color32::from_rgb(95, 185, 255)))
                        .inner_margin(4.0_f32)
                        .rounding(4.0_f32)
                        .show(ui, |ui| {
                            egui::ComboBox::from_id_salt("road_case_selector")
                                .selected_text(self.params.road_case.label())
                                .width(292.0_f32)
                                .show_ui(ui, |ui| {
                                    for rc in RoadCase::ALL {
                                        ui.selectable_value(&mut self.params.road_case, rc, rc.label());
                                    }
                                });
                        });
                    ui.label(format!(
                        "Active Gear: {}  |  Speed FB: {}  |  Torque FB: {}",
                        self.params.road_case.gear_number(),
                        self.speed_wire,
                        self.torque_wire
                    ));

                    ui.separator();
                    ui.label("Forward & Feedback Gains (Integer K > 0)");
                    ui.add(egui::Slider::new(&mut self.params.k1, 1..=100).text("K1 (Forward Gain > 0)"));
                    ui.add(egui::Slider::new(&mut self.params.k2_torque, 1..=20).text("K2 (Torque Num Gain > 0)"));
                    ui.add(egui::Slider::new(&mut self.params.k5_torque_div, 1..=40).text("K5 (Torque Den > 0)"));
                    ui.add(egui::Slider::new(&mut self.params.k3_speed, 1..=20).text("K3 (Speed Num Gain > 0)"));
                    ui.add(egui::Slider::new(&mut self.params.k4_speed_div, 1..=40).text("K4 (Speed Den > 0)"));

                    ui.separator();
                    ui.label("Time Constants 1/(1 + sT) (Integer T > 1)");
                    ui.add(egui::Slider::new(&mut self.params.t1_lag, 2..=100).text("T1 (Parallel Lag > 1)"));
                    ui.add(egui::Slider::new(&mut self.params.t2_lead_lag, 2..=100).text("T2 (Parallel Lead > 1)"));
                    ui.add(egui::Slider::new(&mut self.params.t3_plant, 2..=100).text("Tm (Plant Time Constant > 1)"));
                    ui.add(egui::Slider::new(&mut self.params.ticks_per_frame, 1..=10).text("Simulation Speed"));

                    ui.separator();
                    ui.colored_label(
                        Color32::from_rgb(130, 210, 255),
                        "Open-Source Author: Natska Natsagnyam NAMKHAI,  https://github.com/Natsagnyam/  nanyam22@gmail.com     +447510268289 Viber",
                    );

                    ui.add_space(3.0_f32);
                    ui.strong("Industrial Control Theory & Parallel Lag/Lead in C");
                    ui.label(
                        "True industrial control runs parallel Lag 1/(1 + sT1) and Lead (1 - 1/(1 + sT2)) without an integrator or differentiator, as shown in the code below: For more info & C codes text me on nanyam22@gmail.com +447510268289 Viber,  https://github.com/Natsagnyam/",
                    );

                    ui.add_space(3.0_f32);
                    egui::Frame::none()
                        .fill(Color32::from_rgb(22, 27, 36))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(65, 90, 125)))
                        .inner_margin(5.0_f32)
                        .rounding(4.0_f32)
                        .show(ui, |ui| {
                            ui.monospace(
                                "void lag(int64_t in1, int64_t T, int64_t *out) {\n  if (T < 2) T = 2;\n  static      int64_t         copy_out;\n  *out = copy_out + (in1 - copy_out) / T;\n  copy_out = *out;\n}\n// Parallel Lag-Lead terms (Signed Integer i64, K > 0, T > 1)\nlag(in1, T1, &out1); // Lag term (TP-A)\nlag(in1, T2, &out2); // Lead-start\nsum(in1, (-1) * out2, &lead); // Lead-end TP-B\nsum(out1, lead, &out3);  // Parallel sum\nlag(out3, Tm, &OUTPUT);  // Plant output (TP-C)",
                            );
                        });

                    ui.add_space(6.0_f32);
                    self.draw_flag_and_stamp_block(ui, anim_phase);
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            let elapsed_msec = self.tick_count * TICK_MSEC;
            let elapsed_sec = elapsed_msec as f64 / 1000.0;

            ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                ui.vertical(|ui| {
                    ui.heading("British Industrial Standard Closed-Loop Control — Live Block Diagram & Response");
                    ui.label("Open-Source Author: Natska Natsagnyam NAMKHAI,  nanyam22@gmail.com    +447510268289 Viber");
                    ui.add_space(4.0_f32);
                    ui.label(format!(
                        "Time: {:.2} sec ({} msec)  |  Input Setpoint: {}%  |  Output: {}% (10% / 0.5s Tuned)",
                        elapsed_sec,
                        elapsed_msec,
                        self.ref_input,
                        self.output_pct
                    ));
                    ui.label(format!(
                        "Error: {}%  |  Gear {}: Speed={}, Torque={}",
                        self.sum_err,
                        self.params.road_case.gear_number(),
                        self.speed_wire,
                        self.torque_wire
                    ));
                });
                ui.add_space(12.0_f32);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                    if self.draw_3d_downing_street_button(ui) {
                        self.show_arthur_fullscreen = !self.show_arthur_fullscreen;
                        if self.show_arthur_fullscreen {
                            self.show_downing_street_dispatch = false;
                        }
                    }
                    ui.add_space(10.0_f32);
                    if self.draw_dispatch_text_button(ui) {
                        self.show_downing_street_dispatch = !self.show_downing_street_dispatch;
                        if self.show_downing_street_dispatch {
                            self.show_arthur_fullscreen = false;
                        }
                    }
                    ui.add_space(10.0_f32);
                    if self.draw_angelic_exit_button(ui) {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }                    
                });
            });
            ui.add_space(6.0_f32);

            self.draw_block_diagram(ui);
            ui.add_space(6.0_f32);

            ui.horizontal_wrapped(|ui| {
                let p1_selected = self.active_page == PlotPage::Plot1LiveResponse;
                let p1_btn = egui::Button::new(
                    egui::RichText::new("★ ZOOM 1: Live Staircase")
                        .strong()
                        .color(if p1_selected {
                            Color32::from_rgb(12, 20, 32)
                        } else {
                            Color32::from_rgb(130, 245, 185)
                        }),
                )
                .fill(if p1_selected {
                    Color32::from_rgb(85, 235, 155)
                } else {
                    Color32::from_rgb(24, 48, 38)
                })
                .stroke(Stroke::new(
                    1.8_f32,
                    if p1_selected {
                        Color32::WHITE
                    } else {
                        Color32::from_rgb(80, 220, 140)
                    },
                ))
                .rounding(8.0_f32);

                if ui.add(p1_btn).clicked() {
                    self.active_page = PlotPage::Plot1LiveResponse;
                }

                let p2_selected = self.active_page == PlotPage::Plot2SingleStepDetail;
                let p2_btn = egui::Button::new(
                    egui::RichText::new("⚡ ZOOM 2: 0→2.5s Overshoot (10ms)")
                        .strong()
                        .color(if p2_selected {
                            Color32::from_rgb(18, 18, 28)
                        } else {
                            Color32::from_rgb(255, 220, 110)
                        }),
                )
                .fill(if p2_selected {
                    Color32::from_rgb(255, 195, 55)
                } else {
                    Color32::from_rgb(56, 36, 18)
                })
                .stroke(Stroke::new(
                    1.8_f32,
                    if p2_selected {
                        Color32::WHITE
                    } else {
                        Color32::from_rgb(255, 175, 45)
                    },
                ))
                .rounding(8.0_f32);

                if ui.add(p2_btn).clicked() {
                    self.active_page = PlotPage::Plot2SingleStepDetail;
                    self.reset_single_step_page();
                }

                let p3_selected = self.active_page == PlotPage::Plot3Fast1msDetail;
                let p3_btn = egui::Button::new(
                    egui::RichText::new("🔬 ZOOM 3: 0→0.020s Full (1ms)")
                        .strong()
                        .color(if p3_selected {
                            Color32::from_rgb(12, 18, 30)
                        } else {
                            Color32::from_rgb(130, 225, 255)
                        }),
                )
                .fill(if p3_selected {
                    Color32::from_rgb(95, 215, 255)
                } else {
                    Color32::from_rgb(24, 42, 68)
                })
                .stroke(Stroke::new(
                    1.8_f32,
                    if p3_selected {
                        Color32::WHITE
                    } else {
                        Color32::from_rgb(95, 200, 255)
                    },
                ))
                .rounding(8.0_f32);

                if ui.add(p3_btn).clicked() {
                    self.active_page = PlotPage::Plot3Fast1msDetail;
                    self.reset_page3_1ms();
                }

                match self.active_page {
                    PlotPage::Plot1LiveResponse => {}
                    PlotPage::Plot2SingleStepDetail => {
                        let replay_btn = egui::Button::new(
                            egui::RichText::new("↻ Replay 0→2.5s")
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(Color32::from_rgb(45, 125, 235))
                        .stroke(Stroke::new(1.5_f32, Color32::from_rgb(155, 215, 255)))
                        .rounding(8.0_f32);

                        if ui.add(replay_btn).clicked() {
                            self.reset_single_step_page();
                        }

                        let cap_status = if self.step_page_tick >= PLOT2_MAX_TICKS {
                            "HELD (2.50s)"
                        } else {
                            "CAPTURING"
                        };
                        ui.label(format!(
                            "[{}] Step: {}%  |  TP-A Lag(T1)={} %  |  TP-B Lead={} %  |  TP-C Main Out={} %",
                            cap_status,
                            self.p2_ref_input,
                            self.tp_a_lag_pct,
                            self.tp_b_lead_pct,
                            self.tp_c_main_out_pct
                        ));
                    }
                    PlotPage::Plot3Fast1msDetail => {
                        let replay_p3_btn = egui::Button::new(
                            egui::RichText::new("↻ Replay 0→0.020s")
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(Color32::from_rgb(145, 75, 235))
                        .stroke(Stroke::new(1.5_f32, Color32::from_rgb(215, 175, 255)))
                        .rounding(8.0_f32);

                        if ui.add(replay_p3_btn).clicked() {
                            self.reset_page3_1ms();
                            ctx.request_repaint();
                        }

                        let step_1ms_btn = egui::Button::new(
                            egui::RichText::new("⏭ +1 ms Step")
                                .strong()
                                .color(Color32::from_rgb(12, 24, 18)),
                        )
                        .fill(Color32::from_rgb(110, 235, 165))
                        .stroke(Stroke::new(1.5_f32, Color32::WHITE))
                        .rounding(8.0_f32);

                        if ui.add_enabled(self.page3_tick < PLOT3_MAX_TICKS, step_1ms_btn).clicked() {
                            self.step_page3_1ms();
                            ctx.request_repaint();
                        }

                        let shown_ms = self.page3_tick * PLOT3_TICK_MSEC;
                        let cap_status = if self.page3_tick >= PLOT3_MAX_TICKS {
                            "HELD (20ms)"
                        } else if self.paused {
                            "PAUSED 1ms"
                        } else {
                            "10x SLOW 1ms"
                        };
                        ui.label(format!(
                            "[{}] t={} ms ({:.3}s)  |  TP-A={} %  |  TP-B={} %  |  TP-C={} %",
                            cap_status,
                            shown_ms,
                            shown_ms as f64 / 1000.0,
                            self.p3_tp_a_lag_pct,
                            self.p3_tp_b_lead_pct,
                            self.p3_tp_c_main_out_pct
                        ));
                    }
                }
            });

            ui.add_space(4.0_f32);

            match self.active_page {
                PlotPage::Plot1LiveResponse => {
                    let in_pts = self.history.input_points();
                    let out_pts = self.history.main_output_points();
                    let latest_t = (self.tick_count * TICK_MSEC) as f64 / 1000.0;
                    let window_sec = 10.0_f64;
                    let x_min = (latest_t - window_sec).max(0.0_f64);
                    let x_max = x_min + window_sec;

                    Plot::new("natska_step_plot")
                        .height(ui.available_height() - 8.0_f32)
                        .include_x(x_min)
                        .include_x(x_max)
                        .include_y(0.0)
                        .include_y(125.0)
                        .allow_zoom(false)
                        .allow_drag(false)
                        .y_axis_label("Percentage (%)")
                        .x_axis_label("Time (sec) [1 tick = 10 msec] — Rolling 10.0s Window")
                        .legend(egui_plot::Legend::default())
                        .show(ui, |plot_ui| {
                            plot_ui.set_plot_bounds(egui_plot::PlotBounds::from_min_max(
                                [x_min, 0.0],
                                [x_max, 125.0],
                            ));
                            plot_ui.line(
                                Line::new(in_pts)
                                    .name("Input (Step Change %)")
                                    .color(Color32::from_rgb(80, 220, 140))
                                    .width(2.2_f32),
                            );
                            plot_ui.line(
                                Line::new(out_pts)
                                    .name("TP-C: Main Output (10% / 0.5s Tuned)")
                                    .color(Color32::from_rgb(255, 110, 110))
                                    .width(2.4_f32),
                            );
                        });
                }
                PlotPage::Plot2SingleStepDetail => {
                    let step_in_pts = self.step_page_history.input_points();
                    let tp_a_pts = self.step_page_history.test_point_a_lag_points();
                    let tp_b_pts = self.step_page_history.test_point_b_lead_points();
                    let tp_c_pts = self.step_page_history.main_output_points();

                    Plot::new("natska_page2_single_step_plot")
                        .height(ui.available_height() - 8.0_f32)
                        .include_x(0.0)
                        .include_x(2.5)
                        .include_y(0.0)
                        .include_y(125.0)
                        .allow_zoom(false)
                        .allow_drag(false)
                        .y_axis_label("Percentage (%)")
                        .x_axis_label("Time (sec) [1 tick = 10 msec] — Full 0–2.5s Capture")
                        .legend(egui_plot::Legend::default())
                        .show(ui, |plot_ui| {
                            plot_ui.set_plot_bounds(egui_plot::PlotBounds::from_min_max(
                                [0.0, 0.0],
                                [2.5, 125.0],
                            ));
                            plot_ui.line(
                                Line::new(step_in_pts)
                                    .name("Input Step (0% → 100%)")
                                    .color(Color32::from_rgb(80, 220, 140))
                                    .width(2.0_f32),
                            );
                            plot_ui.line(
                                Line::new(tp_a_pts)
                                    .name("TP-A: Parallel Lag(T1) (%)")
                                    .color(Color32::from_rgb(110, 195, 255))
                                    .width(2.2_f32),
                            );
                            plot_ui.line(
                                Line::new(tp_b_pts)
                                    .name("TP-B: Lead Term (%)")
                                    .color(Color32::from_rgb(255, 205, 90))
                                    .width(2.2_f32),
                            );
                            plot_ui.line(
                                Line::new(tp_c_pts)
                                    .name("TP-C: lag(Tm) Output (%)")
                                    .color(Color32::from_rgb(255, 110, 110))
                                    .width(2.5_f32),
                            );
                        });
                }
                PlotPage::Plot3Fast1msDetail => {
                    let p3_in_pts = self.page3_history.input_points();
                    let p3_tp_a_pts = self.page3_history.test_point_a_lag_points();
                    let p3_tp_b_pts = self.page3_history.test_point_b_lead_points();
                    let p3_tp_c_pts = self.page3_history.main_output_points();

                    Plot::new("natska_page3_1ms_plot")
                        .height(ui.available_height() - 8.0_f32)
                        .include_x(0.0)
                        .include_x(0.020)
                        .include_y(0.0)
                        .include_y(125.0)
                        .allow_zoom(false)
                        .allow_drag(false)
                        .y_axis_label("Percentage (%)")
                        .x_axis_label("Time (sec) [1 tick = 1 msec] — Full 0.000s → 0.020s (All Curves from Origin)")
                        .legend(egui_plot::Legend::default())
                        .show(ui, |plot_ui| {
                            plot_ui.set_plot_bounds(egui_plot::PlotBounds::from_min_max(
                                [0.0, 0.0],
                                [0.020, 125.0],
                            ));
                            plot_ui.line(
                                Line::new(p3_in_pts)
                                    .name("Input Step (0% → 100%)")
                                    .color(Color32::from_rgb(80, 220, 140))
                                    .width(2.2_f32),
                            );
                            plot_ui.line(
                                Line::new(p3_tp_a_pts)
                                    .name("TP-A: Parallel Lag(T1) (%)")
                                    .color(Color32::from_rgb(110, 195, 255))
                                    .width(2.4_f32),
                            );
                            plot_ui.line(
                                Line::new(p3_tp_b_pts)
                                    .name("TP-B: Lead Term (%)")
                                    .color(Color32::from_rgb(255, 205, 90))
                                    .width(2.2_f32),
                            );
                            plot_ui.line(
                                Line::new(p3_tp_c_pts)
                                    .name("TP-C: lag(Tm) Output (%)")
                                    .color(Color32::from_rgb(255, 110, 110))
                                    .width(2.5_f32),
                            );
                        });
                }
            }
        });

        if self.show_arthur_fullscreen {
            let screen = ctx.screen_rect();

            egui::Area::new(egui::Id::new("arthur_fullscreen_overlay"))
                .fixed_pos(screen.min)
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    ui.set_min_size(screen.size());
                    egui::Frame::none()
                        .fill(Color32::BLACK)
                        .show(ui, |ui| {
                            ui.set_min_size(screen.size());
                            let mut image_right_x = screen.min.x;

                            if let Some(tex) = self.arthur_texture.as_ref() {
                                let native_size = tex.size_vec2();
                                let max_bounds = Vec2::new(
                                    (screen.width() * 0.65_f32).min(screen.height() * 1.1_f32),
                                    screen.height(),
                                );
                                let img_resp = ui.allocate_ui_with_layout(
                                    screen.size(),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        ui.add(
                                            egui::Image::new(egui::load::SizedTexture::new(
                                                tex.id(),
                                                native_size,
                                            ))
                                            .max_size(max_bounds)
                                            .maintain_aspect_ratio(true),
                                        )
                                    },
                                );
                                image_right_x = img_resp.inner.rect.max.x;
                            }

                            // Center the larger ancient angelic Royal Stamp in the right-hand black space
                            let empty_left =
                                image_right_x.max(screen.min.x + screen.width() * 0.55_f32);
                            let empty_center_x = (empty_left + screen.max.x) * 0.5_f32;
                            let stamp_r = 92.0_f32;
                            let stamp_center = Pos2::new(
                                empty_center_x.clamp(
                                    empty_left + stamp_r + 16.0_f32,
                                    screen.max.x - stamp_r - 16.0_f32,
                                ),
                                (screen.min.y + 132.0_f32).clamp(
                                    screen.min.y + stamp_r + 16.0_f32,
                                    screen.max.y - stamp_r - 16.0_f32,
                                ),
                            );

                            let stamp_rect =
                                Rect::from_center_size(stamp_center, Vec2::splat(stamp_r * 2.0_f32));
                            let stamp_resp = ui.allocate_rect(stamp_rect, egui::Sense::click());
                            let pressed = stamp_resp.is_pointer_button_down_on() || stamp_resp.clicked();
                            let hovered = stamp_resp.hovered();
                            if hovered {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }

                            let z_shift = if pressed { 4.0_f32 } else { 0.0_f32 };
                            let face_center = Pos2::new(stamp_center.x, stamp_center.y + z_shift);

                            let p = ui.painter();
                            let aura_outer = Color32::from_rgba_unmultiplied(255, 205, 95, 36);
                            let aura_inner = Color32::from_rgba_unmultiplied(255, 232, 155, 68);
                            let ray_gold = Color32::from_rgba_unmultiplied(255, 215, 110, 125);
                            let bronze_rim = Color32::from_rgb(138, 86, 22);
                            let seal_crimson = if hovered {
                                Color32::from_rgb(142, 18, 38)
                            } else {
                                Color32::from_rgb(104, 11, 26)
                            };
                            let gold_radiant = Color32::from_rgb(255, 214, 102);
                            let gold_antique = Color32::from_rgb(218, 165, 64);
                            let white_light = Color32::from_rgb(255, 250, 230);

                            // Ancient angelic aura & 16 celestial light rays
                            p.circle_filled(stamp_center, stamp_r + 22.0_f32, aura_outer);
                            p.circle_filled(stamp_center, stamp_r + 11.0_f32, aura_inner);
                            for i in 0..16 {
                                let angle = (i as f32 / 16.0_f32) * std::f32::consts::TAU;
                                let inner_pt = Pos2::new(
                                    stamp_center.x + (stamp_r + 3.0_f32) * angle.cos(),
                                    stamp_center.y + (stamp_r + 3.0_f32) * angle.sin(),
                                );
                                let outer_pt = Pos2::new(
                                    stamp_center.x + (stamp_r + 17.0_f32) * angle.cos(),
                                    stamp_center.y + (stamp_r + 17.0_f32) * angle.sin(),
                                );
                                p.line_segment([inner_pt, outer_pt], Stroke::new(1.8_f32, ray_gold));
                            }

                            // 3D carved bronze/obsidian depth extrusion
                            for step in (1..=7).rev() {
                                let t = step as f32;
                                p.circle_filled(
                                    Pos2::new(stamp_center.x + 2.0_f32, stamp_center.y + t * 1.4_f32),
                                    stamp_r,
                                    Color32::from_rgb(
                                        (58_u8).saturating_sub((step as u8) * 5),
                                        12,
                                        18,
                                    ),
                                );
                            }

                            // Main royal seal face & sacred concentric rings
                            p.circle_filled(face_center, stamp_r, seal_crimson);
                            p.circle_stroke(face_center, stamp_r, Stroke::new(4.0_f32, gold_radiant));
                            p.circle_stroke(
                                face_center,
                                stamp_r - 5.5_f32,
                                Stroke::new(2.2_f32, bronze_rim),
                            );
                            p.circle_stroke(
                                face_center,
                                stamp_r - 24.0_f32,
                                Stroke::new(2.0_f32, gold_antique),
                            );
                            p.circle_stroke(
                                face_center,
                                stamp_r - 28.0_f32,
                                Stroke::new(1.2_f32, gold_radiant),
                            );

                            // Curved ancient angelic rim text
                            let rim_text = "✦ ANCIENT CELESTIAL ROYAL SEAL ✦ ";
                            let chars: Vec<char> = rim_text.chars().collect();
                            let n = chars.len().max(1);
                            let rim_r = stamp_r - 14.5_f32;
                            for (i, ch) in chars.iter().enumerate() {
                                let angle = -std::f32::consts::FRAC_PI_2
                                    + (i as f32 / n as f32) * std::f32::consts::TAU;
                                let pos = Pos2::new(
                                    face_center.x + rim_r * angle.cos(),
                                    face_center.y + rim_r * angle.sin(),
                                );
                                p.text(
                                    pos,
                                    Align2::CENTER_CENTER,
                                    &ch.to_string(),
                                    FontId::monospace(9.5_f32),
                                    gold_radiant,
                                );
                            }

                            // Angelic crown emblem + C III R + bold oversized ESC (Close removed; no keyboard Esc)
                            p.text(
                                Pos2::new(face_center.x, face_center.y - 34.0_f32),
                                Align2::CENTER_CENTER,
                                "✧ 👑 C III R ✧",
                                FontId::proportional(14.5_f32),
                                gold_radiant,
                            );
                            p.text(
                                Pos2::new(face_center.x, face_center.y - 12.0_f32),
                                Align2::CENTER_CENTER,
                                "ROYAL SEAL",
                                FontId::monospace(10.5_f32),
                                gold_antique,
                            );
                            p.text(
                                Pos2::new(face_center.x, face_center.y + 18.0_f32),
                                Align2::CENTER_CENTER,
                                "ESC",
                                FontId::monospace(24.0_f32),
                                white_light,
                            );
                            p.text(
                                Pos2::new(face_center.x, face_center.y + 17.5_f32),
                                Align2::CENTER_CENTER,
                                "ESC",
                                FontId::monospace(24.0_f32),
                                gold_radiant,
                            );

                            // Only clicking the Royal Stamp exits this overlay (no keyboard Esc)
                            if stamp_resp.clicked() {
                                self.show_arthur_fullscreen = false;
                            }
                        });
                });
        }

        if self.show_downing_street_dispatch {
            let screen = ctx.screen_rect();

            egui::Area::new(egui::Id::new("downing_street_dispatch_fullscreen_overlay"))
                .fixed_pos(screen.min)
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    ui.set_min_size(screen.size());
                    egui::Frame::none()
                        .fill(Color32::from_rgb(14, 20, 32))
                        .inner_margin(24.0_f32)
                        .show(ui, |ui| {
                            ui.set_min_size(screen.size() - Vec2::splat(48.0_f32));
                            ui.horizontal(|ui| {
                                ui.heading(
                                    egui::RichText::new("10 Downing Street Dispatch")
                                        .color(Color32::from_rgb(120, 235, 255)),
                                );
                            });
                            ui.separator();
                            ui.add_space(12.0_f32);

                            let body_h = (ui.available_height() - 12.0_f32).max(200.0_f32);
                            egui::ScrollArea::vertical()
                                .max_height(body_h)
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(FAO_DOWNING_STREET_TEXT)
                                                .size(18.0_f32)
                                                .color(Color32::from_rgb(245, 238, 205)),
                                        )
                                        .wrap(),
                                    );
                                });

                            // 3D ancient angelic stamp on the Mobile (MN) line, shifted left by 6 spaces
                            let base_r = 28.8_f32;
                            let prev_stamp_r =
                                (base_r * 6.0_f32).min(screen.width().min(screen.height()) * 0.42_f32);
                            let stamp_r = prev_stamp_r * 0.5_f32;
                            let six_spaces_left_px = 42.0_f32;
                            let mobile_mn_y = screen.min.y + 158.0_f32;
                            let target_x = screen.max.x - stamp_r - 24.0_f32 - six_spaces_left_px;
                            let center = Pos2::new(
                                target_x.clamp(
                                    screen.min.x + stamp_r + 24.0_f32,
                                    screen.max.x - stamp_r - 24.0_f32,
                                ),
                                mobile_mn_y.clamp(
                                    screen.min.y + stamp_r + 24.0_f32,
                                    screen.max.y - stamp_r - 24.0_f32,
                                ),
                            );

                            let stamp_rect = Rect::from_center_size(center, Vec2::splat(stamp_r * 2.0_f32));
                            let resp = ui.allocate_rect(stamp_rect, egui::Sense::click());
                            let pressed = resp.is_pointer_button_down_on() || resp.clicked();
                            let hovered = resp.hovered();
                            let z_shift = if pressed { 3.5_f32 } else { 0.0_f32 };
                            let face_center = Pos2::new(center.x, center.y + z_shift);

                            if hovered {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }

                            let p = ui.painter();

                            // 1. Soft angelic halo & 12 sacred rays behind the seal
                            let halo_outer_alpha = if hovered { 48_u8 } else { 32_u8 };
                            let halo_inner_alpha = if hovered { 82_u8 } else { 58_u8 };
                            p.circle_filled(
                                center,
                                stamp_r + 14.0_f32,
                                Color32::from_rgba_unmultiplied(255, 205, 105, halo_outer_alpha),
                            );
                            p.circle_filled(
                                center,
                                stamp_r + 7.0_f32,
                                Color32::from_rgba_unmultiplied(255, 232, 160, halo_inner_alpha),
                            );
                            for i in 0..12 {
                                let angle = (i as f32 / 12.0_f32) * std::f32::consts::TAU;
                                let ray_len = if i % 2 == 0 { 13.0_f32 } else { 8.5_f32 };
                                let p_start = Pos2::new(
                                    center.x + (stamp_r + 1.5_f32) * angle.cos(),
                                    center.y + (stamp_r + 1.5_f32) * angle.sin(),
                                );
                                let p_end = Pos2::new(
                                    center.x + (stamp_r + 1.5_f32 + ray_len) * angle.cos(),
                                    center.y + (stamp_r + 1.5_f32 + ray_len) * angle.sin(),
                                );
                                p.line_segment(
                                    [p_start, p_end],
                                    Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(255, 214, 115, 135)),
                                );
                            }

                            // 2. Stepped 3D ancient bronze/crimson extrusion & shadow
                            p.circle_filled(
                                Pos2::new(center.x + 5.0_f32, center.y + 8.0_f32),
                                stamp_r,
                                Color32::from_rgba_unmultiplied(0, 0, 0, 155),
                            );
                            for step in (1..=6).rev() {
                                let t = step as f32;
                                let r_step = (68_u8).saturating_sub((step as u8) * 7);
                                let g_step = (26_u8).saturating_sub((step as u8) * 3);
                                p.circle_filled(
                                    Pos2::new(center.x, center.y + t * 1.15_f32),
                                    stamp_r,
                                    Color32::from_rgb(r_step, g_step, 14),
                                );
                            }

                            // 3. Raised 3D seal face, antique bronze bevel & sacred inner rings
                            let face_fill = if hovered {
                                Color32::from_rgb(146, 20, 30)
                            } else {
                                Color32::from_rgb(112, 14, 22)
                            };
                            let gold_bright = Color32::from_rgb(255, 212, 106);
                            let gold_antique = Color32::from_rgb(214, 158, 62);
                            let coral_ink = Color32::from_rgb(255, 138, 108);
                            let ivory_ink = Color32::from_rgb(255, 250, 232);

                            p.circle_filled(face_center, stamp_r, face_fill);
                            p.circle_stroke(face_center, stamp_r, Stroke::new(3.6_f32, gold_bright));
                            p.circle_stroke(
                                face_center,
                                stamp_r - 3.8_f32,
                                Stroke::new(1.6_f32, gold_antique),
                            );
                            p.circle_stroke(
                                face_center,
                                stamp_r - 20.5_f32,
                                Stroke::new(1.8_f32, gold_antique),
                            );
                            p.circle_stroke(
                                face_center,
                                stamp_r - 23.5_f32,
                                Stroke::new(1.0_f32, gold_bright),
                            );

                            // 4. Upright curved rim inscription ("Save UK Economy from fake Academics • ")
                            let rim_text = "Save UK Economy from fake Academics • ";
                            let chars: Vec<char> = rim_text.chars().collect();
                            let n = chars.len().max(1);
                            let rim_r = stamp_r - 12.2_f32;
                            let glyph_size = (stamp_r * 0.105_f32).clamp(8.5_f32, 13.0_f32);
                            for (i, ch) in chars.iter().enumerate() {
                                let angle = -std::f32::consts::FRAC_PI_2
                                    + (i as f32 / n as f32) * std::f32::consts::TAU;
                                let pos = Pos2::new(
                                    face_center.x + rim_r * angle.cos(),
                                    face_center.y + rim_r * angle.sin(),
                                );
                                p.text(
                                    pos,
                                    Align2::CENTER_CENTER,
                                    &ch.to_string(),
                                    FontId::monospace(glyph_size),
                                    gold_bright,
                                );
                            }

                            // 5. Ancient 4-point celestial star emblem above text
                            let star_y = face_center.y - stamp_r * 0.36_f32;
                            let star_r = (stamp_r * 0.085_f32).max(5.5_f32);
                            let star_pts = vec![
                                Pos2::new(face_center.x, star_y - star_r * 1.45_f32),
                                Pos2::new(face_center.x + star_r * 0.42_f32, star_y - star_r * 0.42_f32),
                                Pos2::new(face_center.x + star_r * 1.45_f32, star_y),
                                Pos2::new(face_center.x + star_r * 0.42_f32, star_y + star_r * 0.42_f32),
                                Pos2::new(face_center.x, star_y + star_r * 1.45_f32),
                                Pos2::new(face_center.x - star_r * 0.42_f32, star_y + star_r * 0.42_f32),
                                Pos2::new(face_center.x - star_r * 1.45_f32, star_y),
                                Pos2::new(face_center.x - star_r * 0.42_f32, star_y - star_r * 0.42_f32),
                            ];
                            p.add(egui::Shape::convex_polygon(
                                star_pts,
                                gold_bright,
                                Stroke::NONE,
                            ));

                            // 6. Center stamp identity & EXIT GATEWAY trigger (click-only exit)
                            p.text(
                                Pos2::new(face_center.x, face_center.y - stamp_r * 0.16_f32),
                                Align2::CENTER_CENTER,
                                "UK CLASSIC",
                                FontId::monospace((stamp_r * 0.115_f32).clamp(8.5_f32, 13.5_f32)),
                                gold_antique,
                            );
                            p.text(
                                Pos2::new(face_center.x, face_center.y + stamp_r * 0.01_f32),
                                Align2::CENTER_CENTER,
                                "INT i64",
                                FontId::monospace((stamp_r * 0.145_f32).clamp(10.0_f32, 17.0_f32)),
                                coral_ink,
                            );
                            p.text(
                                Pos2::new(face_center.x, face_center.y + stamp_r * 0.18_f32),
                                Align2::CENTER_CENTER,
                                "NATSKA",
                                FontId::monospace((stamp_r * 0.135_f32).clamp(9.5_f32, 16.0_f32)),
                                ivory_ink,
                            );
                            p.text(
                                Pos2::new(face_center.x, face_center.y + stamp_r * 0.35_f32),
                                Align2::CENTER_CENTER,
                                "EXIT GATEWAY",
                                FontId::monospace((stamp_r * 0.105_f32).clamp(8.0_f32, 12.5_f32)),
                                gold_bright,
                            );

                            if resp.clicked() {
                                self.show_downing_street_dispatch = false;
                            }
                        });
                });
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_maximized(true),
        ..Default::default()
    };
    eframe::run_native(
        "Natska Industrial Control Loop (egui)",
        options,
        Box::new(|cc| Ok(Box::new(NatskaIntPidApp::new(cc)))),
    )
}
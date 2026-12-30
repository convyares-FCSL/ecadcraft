//! The title bar's and the ribbon's own icons: home, save, undo, redo, settings, report a bug, the
//! window buttons, calculations, filter, table, 3D, and what runs a circuit.

use crate::icons::Pen;

/// Home: a house.
pub(crate) fn home(p: &mut Pen) {
    p.poly(&[(2.0, 7.5), (8.0, 2.0), (14.0, 7.5)], false);
    p.poly(&[(3.75, 6.25), (3.75, 14.0), (12.25, 14.0), (12.25, 6.25)], false);
    p.poly(&[(6.5, 14.0), (6.5, 10.0), (9.5, 10.0), (9.5, 14.0)], false);
}

/// Save: a disk with its label and shutter.
pub(crate) fn save(p: &mut Pen) {
    p.poly(&[(2.0, 2.0), (11.5, 2.0), (14.0, 4.5), (14.0, 14.0), (2.0, 14.0)], true);
    p.rect(5.0, 2.0, 10.5, 5.5);
    p.rect(4.5, 9.0, 11.5, 14.0);
}

/// Undo: an arrow curving back to the left.
pub(crate) fn undo(p: &mut Pen) {
    p.poly(&[(5.5, 3.5), (2.5, 6.5), (5.5, 9.5)], false);
    p.poly(&[(2.5, 6.5), (10.0, 6.5), (12.25, 7.25), (13.5, 9.25), (13.5, 10.25), (12.25, 12.25), (10.0, 13.0), (6.0, 13.0)], false);
}

/// Redo: [`undo`] mirrored.
pub(crate) fn redo(p: &mut Pen) {
    p.poly(&[(10.5, 3.5), (13.5, 6.5), (10.5, 9.5)], false);
    p.poly(&[(13.5, 6.5), (6.0, 6.5), (3.75, 7.25), (2.5, 9.25), (2.5, 10.25), (3.75, 12.25), (6.0, 13.0), (10.0, 13.0)], false);
}

/// Settings: a gear, a ring with eight teeth.
pub(crate) fn gear(p: &mut Pen) {
    p.circle(8.0, 8.0, 2.25);
    p.circle(8.0, 8.0, 4.75);
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        let (s, c) = a.sin_cos();
        p.line((8.0 + 4.75 * c, 8.0 + 4.75 * s), (8.0 + 6.75 * c, 8.0 + 6.75 * s));
    }
}

/// Report a problem: a beetle, its body split down the middle, with six legs.
pub(crate) fn bug(p: &mut Pen) {
    p.rect(5.0, 5.0, 11.0, 14.0);
    p.line((8.0, 7.0), (8.0, 14.0));
    p.poly(&[(5.5, 5.0), (6.0, 2.5), (10.0, 2.5), (10.5, 5.0)], false);
    for y in [7.0, 9.5, 12.0] {
        p.line((2.0, y), (5.0, y));
        p.line((11.0, y), (14.0, y));
    }
}

/// Calculations: the power symbol, a ring open at the top with a bar through the gap.
pub(crate) fn power(p: &mut Pen) {
    p.arc(8.0, 8.75, 5.75, 300.0, 600.0);
    p.line((8.0, 1.5), (8.0, 8.0));
}

/// Minimize: a bar.
pub(crate) fn minimize(p: &mut Pen) {
    p.line((3.0, 8.0), (13.0, 8.0));
}

/// Maximize: a square.
pub(crate) fn maximize(p: &mut Pen) {
    p.rect(3.0, 3.0, 13.0, 13.0);
}

/// Restore: two overlapping squares.
pub(crate) fn restore(p: &mut Pen) {
    p.rect(3.0, 5.5, 10.5, 13.0);
    p.poly(&[(5.5, 5.5), (5.5, 3.0), (13.0, 3.0), (13.0, 10.5), (10.5, 10.5)], false);
}

/// Filter: a funnel.
pub(crate) fn filter(p: &mut Pen) {
    p.poly(&[(2.0, 3.0), (14.0, 3.0), (9.5, 8.5), (9.5, 13.5), (6.5, 12.0), (6.5, 8.5)], true);
}

/// Table: a grid with a header row.
pub(crate) fn table(p: &mut Pen) {
    p.rect(2.0, 3.0, 14.0, 13.0);
    p.line((2.0, 6.5), (14.0, 6.5));
    p.line((2.0, 9.75), (14.0, 9.75));
    p.line((6.5, 3.0), (6.5, 13.0));
}

/// 3D: a cube in three faces.
pub(crate) fn cube(p: &mut Pen) {
    p.poly(&[(8.0, 1.75), (14.0, 4.75), (14.0, 11.25), (8.0, 14.25), (2.0, 11.25), (2.0, 4.75)], true);
    p.poly(&[(2.0, 4.75), (8.0, 7.75), (14.0, 4.75)], false);
    p.line((8.0, 7.75), (8.0, 14.25));
}

/// Image: a framed landscape, two hills under a sun.
pub(crate) fn image(p: &mut Pen) {
    p.rect(2.0, 3.0, 14.0, 13.0);
    p.circle(5.5, 6.25, 1.25);
    p.poly(&[(2.0, 11.5), (5.75, 8.75), (8.0, 10.5), (10.75, 7.25), (14.0, 10.5)], false);
}

/// Lock: a closed padlock.
pub(crate) fn lock(p: &mut Pen) {
    p.rect(3.0, 7.5, 13.0, 14.0);
    p.arc(8.0, 7.5, 3.25, 180.0, 360.0);
}

/// Play: a triangle.
pub(crate) fn play(p: &mut Pen) {
    p.poly(&[(4.5, 2.5), (13.0, 8.0), (4.5, 13.5)], true);
}

/// Pause: two bars.
pub(crate) fn pause(p: &mut Pen) {
    p.rect(3.75, 3.0, 6.25, 13.0);
    p.rect(9.75, 3.0, 12.25, 13.0);
}

/// Step: a bar and a triangle.
pub(crate) fn step(p: &mut Pen) {
    p.line((3.5, 3.0), (3.5, 13.0));
    p.poly(&[(6.5, 3.5), (13.0, 8.0), (6.5, 12.5)], true);
}

/// Stop: a square.
pub(crate) fn stop(p: &mut Pen) {
    p.rect(3.75, 3.75, 12.25, 12.25);
}

/// Flow: an arrow head on a line.
pub(crate) fn flow(p: &mut Pen) {
    p.line((1.5, 8.0), (14.5, 8.0));
    p.poly(&[(6.0, 4.0), (10.5, 8.0), (6.0, 12.0)], false);
}

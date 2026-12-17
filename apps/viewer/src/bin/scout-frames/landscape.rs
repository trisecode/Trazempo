use skia_safe::{Canvas, Image, ImageInfo, surfaces};
use trazempo_viewer::RenderResult;

use super::draw::*;

pub(super) struct Landscape {
    plate: Image,
}

impl Landscape {
    pub(super) fn new(info: &ImageInfo) -> RenderResult<Self> {
        let mut surface =
            surfaces::raster(info, None, None).ok_or("cannot create landscape plate")?;
        let c = surface.canvas();
        sky(c);
        valley(c);
        trail(c);
        Ok(Self {
            plate: surface.image_snapshot(),
        })
    }

    pub(super) fn draw(&self, c: &Canvas, t: f32) {
        c.draw_image(&self.plate, (0., 0.), None);
        // Slow drifting seeds between the camera and the escarpment.
        for id in 0..58 {
            let x = (noise(id * 5 + 600) * 2020. + t * (3. + noise(id + 6) * 7.)) % 2020. - 50.;
            let y = 468. + noise(id * 3 + 700) * 420. + (t * 0.7 + id as f32).sin() * 7.;
            let light = (t * 1.13 + id as f32).sin() * 0.5 + 0.5;
            dot(
                c,
                x,
                y,
                0.65 + noise(id * 7 + 900) * 1.25,
                wash(0xffd4a0, (18. + 105. * light) as u8),
            );
        }
    }

    pub(super) fn foreground(&self, c: &Canvas, t: f32, push: f32) {
        c.save();
        c.translate((-28. * push, 17. * push));
        for id in 0..110u32 {
            let right = id % 2 == 0;
            let distance = noise(id * 3 + 2200);
            let x = if right {
                1935. - 435. * distance
            } else {
                -10. + 285. * distance
            };
            let y = 1086. - (1. - distance) * 135. + noise(id * 3 + 2201) * 55.;
            let height = 20. + (1. - distance) * 89. * noise(id * 3 + 2202);
            let lean = (t * 1.25 + x * 0.008).sin() * 9. + if right { -18. } else { 19. };
            reed(
                c,
                x,
                y,
                height,
                lean,
                if id % 5 == 0 { 0x464052 } else { 0x172134 },
            );
        }
        c.restore();
    }
}

fn sky(c: &Canvas) {
    c.clear(rgb(0x242b51));
    c.draw_rect(
        rect([0., 0., 1920., 688.]),
        &linear(
            (0., 0.),
            (0., 652.),
            &[
                rgb(0x20294e),
                rgb(0x354268),
                rgb(0x6a5d7d),
                rgb(0xbc8091),
                rgb(0xf6b78e),
            ],
        ),
    );
    glow(
        c,
        (1428., 398.),
        472.,
        wash(0xffb57d, 170),
        wash(0xffb57d, 0),
    );
    glow(
        c,
        (1428., 398.),
        163.,
        wash(0xffc69c, 190),
        wash(0xffbf91, 0),
    );

    for id in 0..195 {
        let x = noise(id * 3 + 1000) * 1920.;
        let y = noise(id * 3 + 1001) * 396.;
        let fade = 1. - y / 398.;
        dot(
            c,
            x,
            y,
            0.45 + noise(id * 3 + 1002),
            wash(0xdbe6ff, (fade * 99.) as u8),
        );
    }
    for (x, y, size) in [
        (190., 136., 5.),
        (459., 228., 3.),
        (1198., 104., 4.),
        (1622., 149., 5.),
    ] {
        line(c, (x - size, y), (x + size, y), wash(0xffdbbd, 106), 0.8);
        line(c, (x, y - size), (x, y + size), wash(0xffe8d4, 150), 0.8);
    }
    for (d, color) in [
        (
            "M0 276 Q216 250 353 280T769 293Q620 318 478 308T0 297Z",
            wash(0x3e456b, 82),
        ),
        (
            "M0 334Q161 310 306 340T592 358Q445 363 352 358T0 354Z",
            wash(0xf0aeab, 42),
        ),
        (
            "M1063 329Q1170 323 1284 336T1606 331Q1782 315 1920 333V359Q1734 340 1592 353T1063 329Z",
            wash(0x7b607e, 84),
        ),
        (
            "M64 451Q339 415 553 452T1073 464Q880 480 713 477Q374 443 64 465Z",
            wash(0xffcaac, 50),
        ),
        (
            "M1093 490Q1332 466 1533 488T1920 480V500Q1722 516 1524 501T1093 498Z",
            wash(0xffd4a5, 68),
        ),
    ] {
        c.draw_path(&path(d), &paint(color));
    }
    c.draw_circle(
        (1428., 398.),
        71.,
        &linear(
            (0., 327.),
            (0., 469.),
            &[rgb(0xfff0cd), rgb(0xffcb99), rgb(0xf99b82)],
        ),
    );
    for (y, half_span, opacity) in [
        (423., 67., 36),
        (437., 59., 54),
        (449., 48., 87),
        (457., 37., 101),
    ] {
        line(
            c,
            (1428. - half_span, y),
            (1428. + half_span, y),
            wash(0xd9898f, opacity),
            1.9,
        );
    }
    // Distant migratory silhouettes, small enough to preserve the scale of the valley.
    for (x, y, s) in [(1164., 416., 1.2), (1198., 429., 0.72), (1227., 412., 0.92)] {
        c.save();
        c.translate((x, y));
        c.scale((s, s));
        ink(c, "M-7-2Q-3-4 0 0Q3-3 8-1", wash(0x4b4566, 190), 1.25);
        c.restore();
    }
}

fn valley(c: &Canvas) {
    for (d, a, b) in [
        (
            "M0 517L128 487 193 451 257 476 321 466 438 518 534 502 636 516 765 486 826 450 880 480 917 474 1081 537 1194 526 1304 548 1480 483 1533 493 1622 446 1690 479 1782 450 1920 494V743H0Z",
            0x91758a,
            0xcf99a1,
        ),
        (
            "M0 548L151 514 194 519 291 496 388 538 504 551 593 532 657 532 846 573 918 549 1029 594 1285 567 1394 533 1475 556 1579 529 1672 542 1780 496 1920 540V757H0Z",
            0x6a617d,
            0xa58493,
        ),
        (
            "M0 578Q128 534 289 575T516 570Q698 551 808 616L990 647 1222 608Q1473 555 1554 600Q1656 628 1743 590T1920 580V831H0Z",
            0x4e526d,
            0x7e6e86,
        ),
    ] {
        c.draw_path(&path(d), &linear((0., 467.), (0., 660.), &[rgb(a), rgb(b)]));
    }
    for d in [
        "M0 521L128 488 193 452 257 477 321 467",
        "M768 486L826 451 880 481 917 475",
        "M1552 482L1622 447 1690 480 1782 451",
    ] {
        ink(c, d, wash(0xffd0ac, 108), 1.6);
    }
    // Mist lies below the ridges, not over Scout.
    c.draw_path(
        &path("M622 625Q771 622 932 605T1388 606Q1561 618 1742 600L1718 633 1369 654 756 651Z"),
        &linear(
            (0., 594.),
            (0., 659.),
            &[wash(0xf4b8a9, 0), wash(0xf4b8a9, 98), wash(0xf4b8a9, 0)],
        ),
    );
    c.draw_path(
        &path("M942 658Q1195 612 1474 628T1920 618V744H842Z"),
        &linear((0., 623.), (0., 742.), &[rgb(0x776e88), rgb(0x4b5775)]),
    );
    for id in 0..94 {
        let x = 1000. + noise(id * 3 + 2000) * 875.;
        let y = 641. + noise(id * 3 + 2001) * 77.;
        let width = 4. + noise(id * 3 + 2002) * 56.;
        line(
            c,
            (x, y),
            (x + width, y),
            wash(0xe8acab, (12. + 40. * noise(id + 300)) as u8),
            0.8,
        );
    }
    // A small relay outpost on the ridge provides a concrete destination.
    c.draw_path(
        &path("M1517 626L1558 608 1606 609 1627 628 1645 630 1650 643H1496Z"),
        &paint(rgb(0x3d405b)),
    );
    ink(
        c,
        "M1527 623H1614M1556 610V640M1606 611V638",
        wash(0xe6a594, 118),
        1.3,
    );
    ink(
        c,
        "M1578 608L1590 521 1601 608M1584 562H1596M1582 581H1598M1582 581L1596 562M1584 562L1599 598M1579 598H1599M1564 541H1616M1572 533H1608",
        rgb(0x44435d),
        1.9,
    );
    glow(
        c,
        (1590., 521.),
        17.,
        wash(0xff9e76, 173),
        wash(0xff9e76, 0),
    );
    dot(c, 1590., 521., 2.4, rgb(0xffcc9f));
    for x in [1534., 1543., 1574., 1583., 1592., 1614.] {
        line(c, (x, 631.), (x + 3., 631.), rgb(0xeea681), 1.5);
    }
}

fn trail(c: &Canvas) {
    c.draw_path(
        &path("M0 666Q196 603 384 650T702 671T1129 711Q1298 711 1439 661T1920 678V1080H0Z"),
        &linear(
            (0., 640.),
            (0., 1080.),
            &[rgb(0x4a465f), rgb(0x373747), rgb(0x111c31)],
        ),
    );
    let d = "M0 841Q263 782 527 790Q937 800 1136 748Q1261 716 1354 692Q1281 731 1204 778Q1103 834 1195 865Q1372 920 1636 1080H0Z";
    c.draw_path(
        &path(d),
        &linear(
            (0., 711.),
            (0., 1040.),
            &[
                rgb(0x78606b),
                rgb(0x5c4856),
                rgb(0x494454),
                rgb(0x222b3e),
                rgb(0x161e32),
            ],
        ),
    );
    ink(
        c,
        "M0 843Q263 784 527 792Q937 802 1136 750Q1261 718 1354 694",
        wash(0xf3af92, 135),
        2.4,
    );
    ink(
        c,
        "M0 975Q415 925 726 947T1391 999M0 1028Q448 966 760 983",
        wash(0xcb9385, 34),
        2.1,
    );
    for id in 0..1350 {
        let x = noise(id * 4 + 4400) * 1920.;
        let y = 669. + noise(id * 4 + 4401) * 409.;
        let far = ((y - 669.) / 411.).powi(2);
        let brightness = noise(id * 4 + 4402);
        let hue = if brightness > 0.48 {
            0xdd9b86
        } else {
            0x141c32
        };
        let w = 0.3 + far * (1. + noise(id * 4 + 4403) * 8.);
        oval(
            c,
            [x, y, w, 0.65 + 1.8 * far],
            wash(hue, (15. + brightness * 54.) as u8),
        );
    }
    // Pebble clusters and dry grasses break up the lane's silhouette.
    for id in 0..420 {
        let x = noise(id * 3 + 7100) * 1920.;
        let roll = noise(id * 3 + 7101);
        let edge = 797. + 49. * ((x - 520.) / 740.).sin().abs() - 0.10 * (x - 900.).max(0.);
        let y = if id % 4 == 0 {
            989. + roll * 91.
        } else {
            edge - roll * 96.
        };
        let size = 3. + noise(id * 3 + 7102) * (if y > 900. { 26. } else { 12. });
        reed(
            c,
            x,
            y,
            size,
            0.35 * size,
            if id % 6 == 0 { 0x8c6570 } else { 0x373447 },
        );
    }
    for (x, y, size) in [
        (266., 798., 1.0),
        (717., 794., 0.76),
        (1110., 757., 0.57),
        (1259., 717., 0.36),
    ] {
        c.save();
        c.translate((x, y));
        c.scale((size, size));
        oval(c, [-11., -2., 24., 6.], wash(0x192135, 142));
        ink(c, "M-3 0L-1-26 5-30 8-25 6-2Z", rgb(0x222a40), 3.4);
        ink(c, "M0-21L6-24", rgb(0xfcbb88), 3.2);
        glow(c, (3., -22.), 23., wash(0xffad72, 61), wash(0xffad72, 0));
        c.restore();
    }
}

fn reed(c: &Canvas, x: f32, y: f32, h: f32, lean: f32, color: u32) {
    let mut blade = skia_safe::PathBuilder::new();
    blade
        .move_to((x - 1.6, y))
        .quad_to((x - 2., y - h * 0.68), (x + lean, y - h));
    blade.quad_to((x + 1., y - h * 0.38), (x + 2.6, y)).close();
    c.draw_path(&blade.detach(), &paint(rgb(color)));
}

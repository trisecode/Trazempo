//! Measure the actual native solve and deformed contour ends, not Python reimplementations.
use std::{collections::HashMap, env};
use trazempo_pose::{Point, graph::{Geometry, Graph, PathCommand}};

const EPS: f64 = 1e-7;
fn gap(a: Point, b: Point) -> f64 { (a.0-b.0).hypot(a.1-b.1) }
fn mid(a: Point, b: Point) -> Point { Point((a.0+b.0)/2.,(a.1+b.1)/2.) }
fn angle([a,b,c]: [Point;3]) -> f64 {
    let (x,y,u,v) = (a.0-b.0,a.1-b.1,c.0-b.0,c.1-b.1);
    (x*v-y*u).abs().atan2(x*u+y*v).to_degrees()
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let [neutral, guard, stress] = args.as_slice() else { panic!("usage: probe NEUTRAL GUARD STRESS") };
    let mut planted = HashMap::new();
    for (pose, path) in [("neutral",neutral),("guard",guard),("stress",stress)] {
        let graph = Graph::load(path.as_ref()).unwrap();
        let mut socket_error = 0.0_f64;
        let mut contour_error = 0.0_f64;
        let mut length_error = 0.0_f64;
        let mut count = 0;
        let cast = if pose == "stress" { &['h','e'][..] } else { &['s','t','b'][..] };
        for frame in 0..if pose == "stress" { 2 } else { 1 } {
            let time = f64::from(frame)/24.;
            let nodes: HashMap<_,_> = graph.sample(time).unwrap().into_iter().map(|n| (n.node.id(),n)).collect();
            for actor in cast {
                let name = match actor {'s'=>"short",'t'=>"tall",'b'=>"broad",'h'=>"human",_=>"elastic"};
                let origin = |local: &str| nodes[format!("{name}--{local}").as_str()].world_transform.map_point(Point(0.,0.));
                let mut angles = Vec::new();
                for side in ["near","far"] {
                    for kind in ["arm","leg"] {
                        let leg = kind == "leg";
                        let elastic = *actor == 'e' && !leg;
                        let id = format!("{name}--{side}_{kind}");
                        let sample = graph.sample_arm(&id,time).unwrap().unwrap();
                        let node = &nodes[id.as_str()];
                        let map = |[x,y]: [f64;2]| node.world_transform.map_point(Point(x-sample.target[0],y-sample.target[1]));
                        let [a,b,c] = [sample.joints.shoulder,sample.joints.elbow,sample.joints.wrist].map(map);
                        let interior = angle([a,b,c]);
                        let limits = if leg { [25.,178.] } else { [30.,175.] };
                        assert_eq!(node.node.joint_limits(), if elastic { None } else { Some(limits) });
                        let (expected_angle, factor, reached) = match (pose, side, leg, frame, elastic) {
                            ("stress","near",true,0,_) => (Some(178.),1.,false),
                            ("stress","near",true,1,_) => (Some(25.),1.,false),
                            ("stress","near",false,0,false) => (Some(30.),1.,false),
                            ("stress","far",false,0,false) | ("stress","near",false,1,false) => (Some(175.),1.,false),
                            ("stress","near",false,0,true) => (Some(0.),1.,false),
                            ("stress","far",false,0,true) => (Some(180.),1.15,true),
                            ("stress","near",false,1,true) => (Some(180.),1.25,false),
                            ("neutral","near",false,_,_) => (Some(151.),1.,true),
                            ("neutral","far",false,_,_) => (Some(162.),1.,true),
                            ("neutral",_,true,_,_) => (Some(154.),1.,true),
                            _ => (None,1.,true),
                        };
                        assert_eq!(sample.is_reachable(),reached,"{pose} {id} frame {frame}");
                        if let Some(expected) = expected_angle {
                            assert!((interior-expected).abs()<EPS,"{pose} {id} frame {frame}: {interior} vs {expected}");
                        }
                        let [upper,lower] = node.node.arm().unwrap().lengths;
                        length_error = length_error.max((gap(a,b)-upper*factor).abs()).max((gap(b,c)-lower*factor).abs());
                        for (label, joint) in if leg {[("root",a),("knee",b),("boot",c)]}
                            else {[("shoulder",a),("elbow",b),("hand",c)]} {
                            socket_error = socket_error.max(gap(origin(&format!("{side}_{label}")),joint));
                        }
                        if leg && pose != "stress" {
                            for label in ["heel","toe"] {
                                let p = origin(&format!("{side}_{label}"));
                                let key = (name,side,label);
                                assert!((p.1-625.).abs()<EPS,"{pose} {key:?}: {p:?}");
                                if pose == "neutral" { planted.insert(key,p); }
                                else { assert!(gap(p,planted[&key])<EPS,"moved sole {key:?}"); }
                            }
                        }
                        let shell = format!("{id}-cloth");
                        let shape = graph.sample_shape(&shell,time).unwrap().unwrap();
                        let Geometry::Path { commands } = shape.geometry() else { panic!("missing shell") };
                        assert!(matches!(commands.last(),Some(PathCommand::Close {})));
                        let end = |i| match commands[i] {
                            PathCommand::MoveTo { to } | PathCommand::CubicTo { to,.. } =>
                                nodes[shell.as_str()].world_transform.map_point(to),
                            _ => panic!("expected curved shell"),
                        };
                        // Both original and deep bend use the same shoulder and cuff endpoints.
                        contour_error = contour_error.max(gap(mid(end(0),end(7)),a)).max(gap(mid(end(3),end(4)),c));
                        count += 1;
                        angles.push(interior);
                    }
                }
                println!("{pose:7} {name:7} f{frame} near elbow/knee, far elbow/knee {angles:.3?} deg");
            }
        }
        assert!(socket_error<EPS && contour_error<EPS && length_error<EPS,
                "{pose}: socket={socket_error} contour={contour_error} link={length_error}");
        println!("{pose}: {count} limb samples; max socket/cuff-root/link error {socket_error:.9}/{contour_error:.9}/{length_error:.9} px");
    }
    println!("{} heel/toe landmarks remain fixed at y=625 across poses (drift < {EPS} px)",planted.len());
    println!("human elbow/knee bounds clamp; elastic arms reach 1.15×, cap at 1.25×, and retain sockets");
}

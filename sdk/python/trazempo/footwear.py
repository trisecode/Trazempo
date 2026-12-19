"""Opt-in native footwear artwork for v3 solved legs."""

from copy import deepcopy

from .graph import Template

__all__ = ["fit_footwear"]


def fit_footwear(graph, *, leg, boot, sleeve_id, sleeve, lower_id, lower,
                 sleeve_trim=None, lower_trim=None):
    """Fit two overlapping painted paths to a SceneGraph or Template.

    Author the sleeve in forearm space: the knee is (0, 0), the solved ankle
    is (shin length, 0), and +Y is perpendicular to the shin. Author the
    lower in boot-local space, inheriting the existing wrist group's pitch.
    Use the same opaque base fill for both, with optional outline strokes.
    The sleeve gets a new ID (plus an internal "-outline" pass); it must
    overlap the lower, but not cover the separate sole or welt.

    Trim mappings are ID -> drawable in the corresponding panel's space.
    Sleeve trim may move existing untransformed boot art (e.g. wraps or
    buckles) onto the shaft. A lower or lower trim ID can replace an existing
    untransformed boot drawable in place; its order and ID stay fixed. New lower art is
    drawn at order 0, lower trim at 2. The caller owns the existing rig,
    sole/contact art, and the fit of the panels over the intended poses.
    """
    nodes = graph._nodes
    if not nodes.get(leg, {}).get("parent_space_target"):
        raise ValueError(f"node {leg!r} is not a leg")
    wrist = nodes.get(boot, {})
    if wrist.get("parent") != leg or wrist.get("socket") != "wrist" or "shape" in wrist:
        raise ValueError(f"boot {boot!r} must be a wrist socket of leg {leg!r}")
    fill = sleeve.get("fill", ())
    if len(fill) != 4 or fill[3] != 255 or fill != lower.get("fill"):
        raise ValueError("footwear panels must share an opaque fill")

    staged = Template()
    # Union of two inked silhouettes: the lower covers the sleeve's hidden
    # edge, then the sleeve leather paints out any lower edge inside the shaft.
    # These are siblings of the wrist group; the original draw order within
    # the wrist branch (including its sole and welt) never changes.
    border = staged.shape(f"{sleeve_id}-outline", sleeve, parent=leg, order=wrist["order"] - 1)
    surface = staged.shape(sleeve_id, {k: v for k, v in sleeve.items() if k != "stroke"},
                           parent=leg, order=wrist["order"] + 1)
    for node_id in (border, surface):
        staged.set_socket(node_id, "forearm")
    moved_trim = Template()
    for node_id, drawable in (sleeve_trim or {}).items():
        original = nodes.get(node_id)
        if original is None:
            staged.shape(node_id, drawable, parent=surface)
        elif (node_id in staged._nodes or original.keys() != {'id', 'parent', 'order', 'shape'}
              or original['parent'] != boot):
            raise ValueError(f"duplicate node id {node_id!r}")
        else:
            moved_trim.shape(node_id, drawable, parent=surface, order=original['order'])

    replacements = {}
    lower_trim = lower_trim or {}
    if lower_id in lower_trim:
        raise ValueError(f"duplicate node id {lower_id!r}")
    for node_id, drawable, order in [(lower_id, lower, 0),
                                     *((k, v, 2) for k, v in lower_trim.items())]:
        if node_id in staged._nodes or node_id in moved_trim._nodes:
            raise ValueError(f"duplicate node id {node_id!r}")
        original = nodes.get(node_id)
        if original is None:
            staged.shape(node_id, drawable, parent=boot, order=order)
        elif original.keys() != {"id", "parent", "order", "shape"} or original["parent"] != boot:
            raise ValueError(f"cannot replace footwear art {node_id!r}")
        else:
            replacements[node_id] = deepcopy(drawable)

    graph._insert(staged._nodes)
    nodes.update(moved_trim._nodes)
    for node_id, drawable in replacements.items():
        nodes[node_id]["shape"] = drawable

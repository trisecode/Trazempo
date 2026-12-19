"""Write the shared camera study at BODY/{fixed,directed,effects}/project."""

from pathlib import Path

if __package__:
    from .camera_v08 import write_take
    from .cast_v07 import BODIES
else:
    from camera_v08 import write_take
    from cast_v07 import BODIES


def write_cast(output, *, validator):
    """Write the nine editable cast projects and return their plans by body."""
    return {body: write_take(body, Path(output) / body, validator=validator) for body in BODIES}

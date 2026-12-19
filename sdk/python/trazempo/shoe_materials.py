"""Material parameters for the opt-in cast footwear fits."""

from dataclasses import dataclass
from math import isfinite

__all__ = ['ShoeMaterial', 'SPRING_KNIT', 'RIDING_LEATHER', 'REINFORCED_LEATHER']


@dataclass(frozen=True)
class ShoeMaterial:
    """Cuff height and front compression in local pixels, hinge gain and release seconds."""

    cuff_height: float
    flexibility: float
    release: float
    compression: float

    def __post_init__(self):
        values = (self.cuff_height, self.flexibility, self.release, self.compression)
        if (not all(isfinite(v) for v in values) or not 0 <= self.flexibility <= .92
                or not 0 <= self.compression < self.cuff_height or self.release <= 0):
            raise ValueError('shoe material requires a safe hinge gain, positive release and compression below cuff height')


SPRING_KNIT = ShoeMaterial(18., .92, .16, 4.4)
RIDING_LEATHER = ShoeMaterial(42., .84, .12, 6.)
REINFORCED_LEATHER = ShoeMaterial(28., .46, .09, 2.8)

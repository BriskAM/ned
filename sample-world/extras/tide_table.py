"""Prints the hours when the ford can be crossed."""

FLOOD_HOURS = {"Thaw": 5, "Frost": 2, "Shear": 1}


def crossing_hours(month: str, day_length: int = 14) -> int:
    # The ford closes while the water is high.
    return day_length - FLOOD_HOURS.get(month, 0)


if __name__ == "__main__":
    for month in FLOOD_HOURS:
        print(f"{month}: {crossing_hours(month)} hours")

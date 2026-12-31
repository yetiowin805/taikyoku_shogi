"""Does geometry predict losing the last royal to a Shitennou? Needs numpy, pandas and statsmodels."""

import pathlib

import numpy as np
import pandas as pd
import statsmodels.api as sm

HERE = pathlib.Path(__file__).parent


def main():
    d = pd.read_csv(HERE / "exposed.csv.xz")
    d = d[d.check == 0]
    lost = np.where(d.side == 0, d.result == "WhiteWins", d.result == "BlackWins")
    game = (d.src + d.slot.astype(str)).astype("category").cat.codes
    mask = d.safe_axes
    columns = {
        "lead": d.lead.clip(-6000, 6000) / 1000,
        "to_move": d.to_move,
        "safe": np.log1p(d.safe),
        "two axes": mask.map(int.bit_count) >= 2,
        "perpendicular": (mask & 3 == 3) | (mask & 12 == 12),
        "mateable": np.log1p(d.mating_squares),
    }
    models = {
        "safe squares and perpendicular": ("safe", "perpendicular"),
        "and exits on any two axes": ("safe", "two axes", "perpendicular"),
        "and mating squares": ("safe", "two axes", "perpendicular", "mateable"),
    }
    print(f"{len(d)} turns, {game.nunique()} games. z scores, errors clustered by game")
    for plies in (10, 20, 40):
        y = (lost & (d.turns - d.turn <= plies)).astype(float)
        for name, extra in models.items():
            x = sm.add_constant(pd.DataFrame({k: columns[k] for k in ("lead", "to_move", *extra)}).astype(float))
            fit = sm.GLM(y, x, family=sm.families.Binomial()).fit(cov_type="cluster", cov_kwds={"groups": game})
            print(f"  {plies} plies, {name:32}", "  ".join(f"{k} {fit.tvalues[k]:+.1f}" for k in extra))


if __name__ == "__main__":
    main()

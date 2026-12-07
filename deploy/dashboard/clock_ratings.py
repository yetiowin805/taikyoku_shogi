"""Compute dashboard rating tables with the production fitter, once per clock."""

from collections import Counter
from html import escape

CLOCKS = {"1+1": (60000, 1000), "15+5": (900000, 5000)}


def clock_tables(state, fit):
    tables = {}
    for label, (initial, increment) in CLOCKS.items():
        clock = {"initial_ms": initial, "increment_ms": increment}
        slots = [
            game
            for game in state["slots"]
            if game["status"] == "done"
            and game["score_a"] is not None
            and (game.get("time_control") or {"initial_ms": 60000, "increment_ms": 1000}) == clock
        ]
        counts = Counter(name for game in slots for name in (game["model_a"], game["model_b"]))
        rows = []
        if slots:
            filtered = dict(
                state,
                slots=slots,
                entrants=[entry for entry in state["entrants"] if entry["id"] in counts],
                retired=[name for name in state["retired"] if name in counts],
            )
            result = fit(filtered)
            for number, component in enumerate(result["components"], 1):
                if len(component) >= 3:
                    rows.extend(
                        (name, result["ratings"][name], counts[name], number, len(component)) for name in component
                    )
        tables[label] = {"games": len(slots), "rows": sorted(rows, key=lambda row: -row[1])}
    return tables


def render(tables, total):
    parts = [
        '<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width">',
        '<title>Ratings by time control</title><style>body{font:16px system-ui;color:#172336;max-width:66em;'
        'margin:2em auto;padding:0 1em}nav a{margin-right:2em}table{border-collapse:collapse}td,th{padding:.4em '
        '.7em;text-align:right;border-bottom:1px solid #ddd}td:first-child,th:first-child{text-align:left}</style>',
        '<nav><a href="nnue-tournament-react.html#ratings">Combined ratings</a>'
        '<a href="#fast">1+1</a><a href="#slow">15+5</a></nav>',
        f'<h1>Ratings by time control</h1><p>{total:,} completed tournament games. Each fit uses only games '
        'at that clock. Rows are shown for strongly connected components with at least three agents. '
        'Draws link both directions. Comparisons across components use the fitter’s placement convention.</p>',
    ]
    for label, data in tables.items():
        anchor = "fast" if label == "1+1" else "slow"
        parts.append(
            f'<h2 id="{anchor}">{label}</h2><p>{data["games"]:,} games · {len(data["rows"])} eligible agents</p>'
            '<table><thead><tr><th>Agent</th><th>Rating</th><th>Games at clock</th><th>SCC</th><th>SCC size</th>'
            '</tr></thead><tbody>'
        )
        for name, rating, games, component, size in data["rows"]:
            parts.append(
                f'<tr><td>{escape(name.removeprefix("NNUE_W"))}</td><td>{rating:.1f}</td><td>{games}</td>'
                f'<td>{component}</td><td>{size}</td></tr>'
            )
        parts.append("</tbody></table>")
    return "".join(parts) + "</html>"


def embed(tables, total):
    """Self-contained control mounted beside the dashboard's ratings view."""
    import json
    from pathlib import Path

    payload = json.dumps(tables, separators=(",", ":")).replace("<", r"\u003c")
    template = Path(__file__).with_name("clock-ratings-panel.html").read_text()
    return template.replace("__CLOCK_TABLES__", payload).replace("__TOTAL__", f"{total:,}")

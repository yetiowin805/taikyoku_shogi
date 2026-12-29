# Web GUI

Svelte + Vite frontend for Play and Debug. The Rust binary (`cargo serve`)
serves the API and, in production, the built `web/dist`.

## Build

From the repo root (after `npm install` in `web/`):

```bash
cd web && npm run build && cd ..
cargo serve                 # http://127.0.0.1:3000
```

## Development (hot reload)

```bash
# terminal 1
cargo serve

# terminal 2
cd web && npm run dev       # http://127.0.0.1:5173 (proxies /api)
```

## Usage

Open the UI, switch **Play** / **Analysis** / **Debug**, load games, and click pieces to move.

The board starts in **Kanji** mode. Black's pieces point up, White's point
down, and promoted pieces show their current type in red. Hover over a piece
or select it to see its full inscription, English name, abbreviation, side
and square. Choose **ABC** for upright, color-coded abbreviations. The move
record and analysis lines follow the board setting. They show full English
names in ABC mode or when the Japanese font is unavailable. The browser
remembers this preference when local storage is available.

Use **+** and **−** to zoom around a selected piece or the center of the view.
Scroll to pan and click the percentage to fit the full board again.
Blue dots show destinations, red outlines show captures, and a green outline
means the piece can stop there. For a piece that takes several steps, click each
landing in turn, then click the last one again to stop. Click the starting square
to return there where that is allowed, or any other square to start over. When offered a promotion, click the dark
green square to promote or the light square to keep the current piece.

In **Play**, the **Alpha-beta** panel sets depth / model / time for `ab`. **Runs** can start `ab vs ab` (or vs `mi`) autoplay and stop/save when done.

The game list includes `games/` and `data/raw/games/`. Loading a v2 training game applies its embedded start position (not always the opening).

Loaded games with recorded scores show separate evaluation lines for the Black
agent (solid blue) and White agent (dashed amber). Colors identify the evaluating
agent; B+ / W+ still identify which side is ahead. Hover to compare the nearest
score from each agent, or click / drag to scrub the game. Offline eval traces
use a single neutral line because they come from one model.

Coordinates in the UI are shogi-style (file 1 = rightmost, rank 1 = top). Engine JSON / TSFEN stay 0-based — see [`src/README.md`](../src/README.md).

### Maintaining the inscriptions

[`pieceFaces.js`](src/lib/pieceFaces.js) maps each current engine type to
its Japanese name and, if applicable, the name on the back. The chooser
needs both because the API's short symbols can be empty or shared. Compare
the [Taikyoku piece list](https://shogitter.com/rule/大局将棋/koma) for
traditional names. The board follows this engine where variants differ,
including 横将 for `SideGeneral`. The left and right howling dogs carry
explicit 左 and 右 qualifiers. Run `npm test` in `web/` to check the table
against `PieceType` and `promotes_to()` in the Rust source.

The build ships a [licensed subset](public/fonts/OFL.txt) of Noto Serif CJK
JP. No system Japanese font or network access is needed. If adding new
characters, include them in `public/fonts/taikyoku.woff2` along with the
existing inscriptions and rank numerals. If the font fails to load, the board
uses **ABC**.

### Playing with NNUE

The model selectors discover checkpoint JSON files recursively under `models/`.
Place each NNUE descriptor beside its referenced weights (for example,
`models/nnue-v2/NNUE_W512_v2.json` and its content-addressed `.bin`). Missing
weight files are omitted from the list; manifests and metrics are not models.
Click the models refresh button after adding files.

Choose **Alpha-beta / NNUE** as a side's controller and select its model under
**Engine models**. Set the other side to **Human** to play yourself, or select
another engine/model and use **Start with controllers** to watch a match.
The initial search settings are depth 8 with a 3,000 ms time limit.

### Reviewing a game

Load a game in **Play** or on an empty **Analysis** board. The **Move record**
lists each ply from the starting position. The piece points up for Black and
down for White. A route includes any intermediate squares and a trailing
`+` marks promotion. Hover a clipped entry for its full route.

- Click a row or drag the slider or graph to jump. Enter a number in **Ply**
  to go to an exact position. Left and Right step one move, Home and End
  jump to the first and last positions. Shortcuts leave text and form controls alone.
- The center play button replays recorded moves. Replay pauses the engine
  and AI controllers. Playing a different move drops the old continuation
  and its scores.
- Hover a move or the graph for the search score, pre-move static evaluation
  and node count when available. Each graph reading shows its own sample ply.
  The graph uses a static score when the recorded search score is missing.
- Open **Analysis** and click **Start** for live engine lines. Hover a
  candidate to isolate its arrow. Click to pin it and click again to release.
  Expand **Engine settings** to change the model, CPU budget, depths and line count.

On desktop, the vertical bar uses a fixed engine score scale of ±10,000.
Black fills from below and White from above. The bar uses the current engine
result when available, otherwise an exact game reading for that position.
It stays hidden when there is no reading. Raw search scores can exceed the
plot limits. Scores from AI moves played in the GUI last until the session is
reloaded. The saved game format is unchanged.

Rebuild both the frontend and the Rust server. The server supplies
`move_record` on initial state and successful load. With an older server,
the GUI can only label moves around positions you have visited.

## Piece selection

The GUI requests `GET /api/moves?file=10&rank=11&compact=true` when selecting
a piece. Successful compact responses contain only `ok`, `message` and `moves`.
Omit `compact` for a full session snapshot. Errors keep the full response in
both modes. Use `GET /api/state` to refresh after a change from another client.

import { pieceFaces } from './pieceFaces.js';

// Draw and hit-test in the same logical coordinates at every zoom level.
export const N = 36;
export const CELL = 28;
const PAD = 32;
export const SIZE = N * CELL + 2 * PAD;

export function squareCenter(file, rank) {
  return {
    x: PAD + (N - file + 0.5) * CELL,
    y: PAD + (rank - 0.5) * CELL,
  };
}

export function squareAt(rect, clientX, clientY) {
  const col = Math.floor(((clientX - rect.left) * SIZE / rect.width - PAD) / CELL);
  const row = Math.floor(((clientY - rect.top) * SIZE / rect.height - PAD) / CELL);
  if (col >= 0 && col < N && row >= 0 && row < N) return { file: N - col, rank: row + 1 };
  return null;
}

export function rankName(n) {
  const digits = ['', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
  const tens = Math.floor(n / 10);
  return (tens ? (tens === 1 ? '' : digits[tens]) + '十' : '') + digits[n % 10];
}

export function englishName(type) {
  return type?.replace(/([a-z])([A-Z])/g, '$1 $2') || 'Unknown piece';
}

export function pieceName(type, kanji) {
  const title = englishName(type);
  const face = kanji && pieceFaces[type]?.[0];
  return { title, text: face || title, lang: face ? 'ja' : 'en' };
}

export function latinLabel(piece) {
  const initials = piece.piece_type?.match(/[A-Z]/g)?.join('');
  return (piece.promoted ? '+' : '') + (piece.symbol || initials || '?');
}

export function drawGrid(ctx, kanji) {
  const wood = ctx.createLinearGradient(0, 0, SIZE, SIZE);
  wood.addColorStop(0, '#f6d395');
  wood.addColorStop(0.5, '#edc17d');
  wood.addColorStop(1, '#e5ae67');
  ctx.fillStyle = wood;
  ctx.fillRect(0, 0, SIZE, SIZE);
  ctx.strokeStyle = '#75502a';
  ctx.lineWidth = 1;
  ctx.beginPath();
  for (let i = 1; i < N; i++) {
    const at = PAD + i * CELL;
    ctx.moveTo(at, PAD);
    ctx.lineTo(at, SIZE - PAD);
    ctx.moveTo(PAD, at);
    ctx.lineTo(SIZE - PAD, at);
  }
  ctx.stroke();
  ctx.strokeStyle = '#473019';
  ctx.lineWidth = 2;
  ctx.strokeRect(PAD, PAD, N * CELL, N * CELL);

  ctx.fillStyle = '#432d1a';
  for (let i = 6; i < N; i += 6) {
    for (let j = 6; j < N; j += 6) {
      ctx.beginPath();
      ctx.arc(PAD + i * CELL, PAD + j * CELL, 3, 0, 2 * Math.PI);
      ctx.fill();
    }
  }

  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.font = '500 14px sans-serif';
  for (let i = 1; i <= N; i++) {
    const { x, y } = squareCenter(i, i);
    ctx.fillText(i, x, PAD / 2);
    ctx.fillText(i, x, SIZE - PAD / 2);
    ctx.fillText(i, PAD / 2, y);
    if (!kanji) ctx.fillText(i, SIZE - PAD / 2, y);
  }
  if (kanji) {
    ctx.font = '14px Taikyoku';
    for (let i = 1; i <= N; i++) {
      ctx.fillText(rankName(i), SIZE - PAD / 2, squareCenter(i, i).y, PAD - 4);
    }
  }
}

// Use familiar one-character inscriptions where they are unambiguous.
// All other tiles keep the distinguishing characters, even at board scale.
const shortFaces = {
  歩兵: '歩', 香車: '香', 桂馬: '桂', 銀将: '銀', 金将: '金',
  玉将: '玉', 角行: '角', 飛車: '飛', 仲人: '仲',
};

export function drawLabel(ctx, kanji, latin, ink) {
  ctx.fillStyle = ink;
  ctx.textAlign = 'center';
  if (!kanji) {
    ctx.textBaseline = 'middle';
    ctx.font = 'bold 14px sans-serif';
    ctx.fillText(latin, 0, 1, 19);
    return;
  }
  const chars = [...(shortFaces[kanji] || kanji)];
  ctx.font = '20px Taikyoku';
  ctx.textBaseline = 'alphabetic';
  if (chars.length === 1) {
    ctx.fillText(chars[0], 0, 8.5, 18);
  } else {
    // Wide, vertically compressed type like a two-line shogi inscription.
    // For three characters the qualifier sits above a pair, e.g. 左 / 山鷲.
    ctx.scale(0.74, 0.50);
    ctx.fillText(chars[0], 0, 0);
    ctx.fillText(chars.slice(1).join(''), 0, 20, chars.length === 3 ? 26 : 20);
  }
}

export function drawPiece(ctx, piece, kanji, selected) {
  const { x, y } = squareCenter(piece.file, piece.rank);
  const white = piece.color === 'White';
  const face = kanji && pieceFaces[piece.piece_type]?.[0];
  ctx.save();
  ctx.translate(x, y);
  if (white) ctx.rotate(Math.PI);
  ctx.beginPath();
  ctx.moveTo(0, -13);
  ctx.lineTo(9.5, -9.5);
  ctx.lineTo(12, 12);
  ctx.lineTo(-12, 12);
  ctx.lineTo(-9.5, -9.5);
  ctx.closePath();
  ctx.fillStyle = selected ? '#b2f0cd' : '#fff0c2';
  ctx.strokeStyle = selected ? '#134f42' : '#5e3b19';
  ctx.lineWidth = 1;
  ctx.lineJoin = 'round';
  ctx.fill();
  ctx.stroke();
  // Keep the legacy abbreviations upright and color-coded.
  if (!face && white) ctx.rotate(Math.PI);
  const red = face ? piece.promoted : white;
  drawLabel(ctx, face, face ? '' : latinLabel(piece), red ? '#b22017' : '#211810');
  ctx.restore();
}

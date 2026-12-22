// SPDX-License-Identifier: AGPL-3.0-only
import qrcode from 'qrcode-generator';

/** An SVG string for `text`. Uses `currentColor` so it follows light and dark mode. */
export function qrSvg(text: string): string {
  const qr = qrcode(0, 'M');
  qr.addData(text, 'Byte');
  qr.make();
  const n = qr.getModuleCount();
  let d = '';
  for (let y = 0; y < n; y++) {
    for (let x = 0; x < n; x++) {
      if (qr.isDark(y, x)) d += `M${x},${y}h1v1h-1z`;
    }
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="-2 -2 ${n + 4} ${n + 4}" shape-rendering="crispEdges" role="img" aria-label="QR code for the invitation"><path fill="currentColor" d="${d}"/></svg>`;
}

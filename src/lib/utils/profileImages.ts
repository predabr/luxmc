export function encodeProfileImage(canvas: HTMLCanvasElement): string {
    for (const quality of [.92, .85, .78, .68, .55]) {
        const value = canvas.toDataURL('image/webp', quality);
        if (value.length < 250000) return value;
    }
    throw new Error('image-size');
}

export async function imageDimensions(file: Blob): Promise<{ width: number; height: number } | null> {
    const head = new Uint8Array(await file.slice(0, 65536).arrayBuffer());
    const view = new DataView(head.buffer, head.byteOffset, head.byteLength);
    const text = (start: number, length: number) => String.fromCharCode(...head.subarray(start, start + length));
    if (head.length >= 24 && head[0] === 0x89 && text(1, 3) === 'PNG') {
        return { width: view.getUint32(16), height: view.getUint32(20) };
    }
    if (head.length >= 10 && (text(0, 6) === 'GIF87a' || text(0, 6) === 'GIF89a')) {
        return { width: view.getUint16(6, true), height: view.getUint16(8, true) };
    }
    if (head.length >= 30 && text(0, 4) === 'RIFF' && text(8, 4) === 'WEBP') {
        const chunk = text(12, 4);
        if (chunk === 'VP8 ') { return { width: view.getUint16(26, true) & 0x3fff, height: view.getUint16(28, true) & 0x3fff }; }
        if (chunk === 'VP8L') { const bits = view.getUint32(21, true); return { width: (bits & 0x3fff) + 1, height: ((bits >>> 14) & 0x3fff) + 1 }; }
        if (chunk === 'VP8X') { return { width: (view.getUint8(24) | view.getUint8(25) << 8 | view.getUint8(26) << 16) + 1, height: (view.getUint8(27) | view.getUint8(28) << 8 | view.getUint8(29) << 16) + 1 }; }
        return null;
    }
    if (head.length >= 4 && head[0] === 0xff && head[1] === 0xd8) {
        let offset = 2;
        while (offset + 9 < head.length) {
            if (head[offset] !== 0xff) { offset++; continue; }
            const marker = head[offset + 1];
            if (marker === 0xd8 || marker === 0x01 || marker >= 0xd0 && marker <= 0xd7) { offset += 2; continue; }
            const length = view.getUint16(offset + 2);
            if (marker >= 0xc0 && marker <= 0xcf && marker !== 0xc4 && marker !== 0xc8 && marker !== 0xcc) {
                return { width: view.getUint16(offset + 7), height: view.getUint16(offset + 5) };
            }
            if (length < 2) return null;
            offset += 2 + length;
        }
        return null;
    }
    return null;
}

export function profileCover(preset: 'prism' | 'aurora' | 'horizon' | 'constellation'): string {
    const canvas = document.createElement('canvas');
    canvas.width = 1280; canvas.height = 384;
    const context = canvas.getContext('2d');
    if (!context) throw new Error('canvas');
    const tokens = getComputedStyle(document.documentElement);
    const raw = (token: string) => tokens.getPropertyValue(`--${token}`).trim().split(/\s+/).map(Number);
    const color = (token: string, alpha = 1) => `rgb(${tokens.getPropertyValue(`--${token}`).trim()} / ${alpha})`;
    const mix = (a: string, b: string, t: number, alpha = 1) => {
        const ca = raw(a), cb = raw(b);
        const ch = ca.map((v, i) => Math.round(v + (cb[i] - v) * t));
        return `rgb(${ch.join(' ')} / ${alpha})`;
    };
    let seed = preset === 'prism' ? 41 : preset === 'aurora' ? 97 : preset === 'horizon' ? 13 : 71;
    const rand = () => { seed = (seed * 16807) % 2147483647; return (seed - 1) / 2147483646; };
    const W = canvas.width, H = canvas.height;
    const poly = (points: number[][], fill: string) => {
        context.fillStyle = fill; context.beginPath();
        points.forEach(([x, y], i) => i === 0 ? context.moveTo(x, y) : context.lineTo(x, y));
        context.closePath(); context.fill();
    };
    const line = (points: number[][], stroke: string, width = 1.6) => {
        context.strokeStyle = stroke; context.lineWidth = width; context.lineCap = 'round'; context.lineJoin = 'round';
        context.beginPath();
        points.forEach(([x, y], i) => i === 0 ? context.moveTo(x, y) : context.lineTo(x, y));
        context.stroke();
    };
    const glow = (x: number, y: number, r: number, token: string, alpha: number) => {
        const g = context.createRadialGradient(x, y, 0, x, y, r);
        g.addColorStop(0, color(token, alpha));
        g.addColorStop(.55, color(token, alpha * .32));
        g.addColorStop(1, color(token, 0));
        context.fillStyle = g; context.fillRect(0, 0, W, H);
    };
    const sky = (top: string, bottom: string) => {
        const g = context.createLinearGradient(0, 0, 0, H);
        g.addColorStop(0, top); g.addColorStop(1, bottom);
        context.fillStyle = g; context.fillRect(0, 0, W, H);
    };
    const stars = (count: number, alpha: number, maxY = H * .92) => {
        for (let i = 0; i < count; i++) {
            const x = rand() * W, y = rand() * maxY, r = rand() < .07 ? 2.4 : rand() < .3 ? 1.5 : .9;
            context.fillStyle = color(rand() < .28 ? 'brand-200' : 'fg', alpha * (.35 + rand() * .65));
            context.beginPath(); context.arc(x, y, r, 0, Math.PI * 2); context.fill();
            if (r > 2.2) line([[x - 8, y], [x + 8, y]], color('brand-200', alpha * .55), 1), line([[x, y - 8], [x, y + 8]], color('brand-200', alpha * .55), 1);
        }
    };
    const ridge = (baseY: number, amp: number, fill: string, edge: string, phase: number) => {
        const points: number[][] = [];
        for (let x = 0; x <= W; x += 20) points.push([x, baseY - Math.abs(Math.sin(x / 190 + phase)) * amp - Math.sin(x / 59 + phase * 2) * amp * .14]);
        poly([[0, H], ...points, [W, H]], fill);
        line(points, edge, 2);
    };
    if (preset === 'prism') {
        sky(mix('brand-950', 'bg-overlay', .35), color('bg-overlay'));
        glow(880, 150, 500, 'brand-500', .42); glow(280, 340, 430, 'brand-800', .34); glow(1170, 60, 340, 'amethyst-500', .22);
        stars(100, .65, 300);
        const shards: Array<[number[], string]> = [
            [[742, 384, 792, 52, 842, 384], 'amethyst-500'], [[824, 384, 880, 6, 936, 384], 'brand-400'],
            [[906, 384, 968, 84, 1030, 384], 'brand-300'], [[660, 384, 706, 150, 752, 384], 'amethyst-400'],
            [[1010, 384, 1078, 176, 1146, 384], 'brand-500'], [[300, 384, 372, 132, 444, 384], 'brand-800'],
            [[150, 384, 214, 216, 278, 384], 'brand-600'], [[470, 384, 528, 206, 586, 384], 'amethyst-500']
        ];
        for (const [[x1, y1, x2, y2, x3, y3], token] of shards) {
            const mx = (x1 + x3) / 2;
            poly([[x1, y1], [x2, y2], [mx, y1]], mix(token, 'brand-100', .42, .96));
            poly([[mx, y1], [x2, y2], [x3, y3]], mix(token, 'bg-overlay', .38, .97));
            line([[x2, y2], [mx, y1]], color('brand-100', .85), 2);
            line([[x1, y1], [x2, y2]], color('brand-300', .55), 2);
            for (const t of [.35, .6]) line([[x2 + (mx - x2) * t, y2 + (y1 - y2) * t], [x2 + (x1 - x2) * t, y2 + (y1 - y2) * t]], color('fg', .22), 1);
        }
        for (let i = 0; i < 28; i++) {
            const x = rand() * W, y = rand() * 300, s = 4 + rand() * 9;
            poly([[x, y - s], [x + s * .6, y], [x, y + s], [x - s * .6, y]], color('brand-300', .35 + rand() * .55));
        }
        const cx = 880, cy = 150, s = 58;
        context.save(); context.shadowColor = color('brand-400', .75); context.shadowBlur = 34;
        poly([[cx, cy - s], [cx + s * .72, cy], [cx, cy + s], [cx - s * .72, cy]], color('brand-100'));
        context.restore();
        poly([[cx, cy - s], [cx + s * .72, cy], [cx, cy]], color('brand-300'));
        poly([[cx, cy], [cx + s * .72, cy], [cx, cy + s]], color('brand-600'));
        line([[cx, cy - s], [cx + s * .72, cy], [cx, cy + s], [cx - s * .72, cy], [cx, cy - s]], color('brand-50'), 3);
    } else if (preset === 'aurora') {
        sky(mix('brand-950', 'bg-overlay', .3), color('bg-overlay'));
        glow(640, 50, 620, 'amethyst-500', .3); glow(1050, 130, 460, 'brand-500', .3);
        stars(230, .85, 320);
        const bands: Array<[number, number, string, number]> = [[70, 46, 'success', .55], [122, 58, 'brand-400', .6], [38, 36, 'amethyst-400', .55]];
        context.save(); context.globalCompositeOperation = 'screen';
        bands.forEach(([baseY, amp, token, alpha], band) => {
            for (let x = -20; x < W + 20; x += 7) {
                const y = baseY + Math.sin(x / 210 + band * 1.7) * amp + Math.sin(x / 63 + band) * 12;
                const length = 150 + 70 * Math.sin(x / 170 + band * 2.3) ** 2;
                const a = alpha * (.3 + .7 * Math.abs(Math.sin(x / 240 + band)));
                context.strokeStyle = token === 'success' ? mix('success', 'brand-400', .5, a) : color(token, a); context.lineWidth = 7; context.lineCap = 'round';
                context.shadowColor = color(token, .65); context.shadowBlur = 16;
                context.beginPath(); context.moveTo(x, y); context.lineTo(x + 26, y + length); context.stroke();
            }
        });
        context.restore();
        const edge: number[][] = [];
        for (let x = 0; x <= W; x += 16) edge.push([x, 196 + Math.sin(x / 210) * 46 + Math.sin(x / 63) * 12]);
        line(edge, color('brand-100', .8), 3);
        ridge(332, 86, mix('brand-950', 'bg-overlay', .25), color('brand-300', .45), 1.1);
        ridge(364, 58, color('bg-overlay'), color('brand-300', .4), 3.2);
        for (let i = 0; i < 70; i++) {
            const x = rand() * W, y = 352 + rand() * 26;
            line([[x, y], [x + 14 + rand() * 46, y]], color('brand-300', .12 + rand() * .3), 2);
        }
    } else if (preset === 'horizon') {
        const g = context.createLinearGradient(0, 0, 0, H);
        g.addColorStop(0, mix('brand-950', 'bg-overlay', .2)); g.addColorStop(.42, mix('brand-900', 'brand-600', .45));
        g.addColorStop(.72, mix('brand-500', 'warning', .42)); g.addColorStop(1, color('bg-overlay'));
        context.fillStyle = g; context.fillRect(0, 0, W, H);
        stars(140, .7, 190);
        glow(900, 215, 430, 'warning', .55);
        context.save(); context.shadowColor = color('warning', .6); context.shadowBlur = 40;
        context.fillStyle = color('brand-100'); context.beginPath(); context.arc(900, 215, 92, 0, Math.PI * 2); context.fill(); context.restore();
        context.strokeStyle = color('brand-50', .9); context.lineWidth = 3;
        context.beginPath(); context.arc(900, 215, 92, 0, Math.PI * 2); context.stroke();
        for (const r of [118, 148]) {
            context.strokeStyle = color('brand-300', .55); context.lineWidth = 2;
            context.beginPath(); context.arc(900, 215, r, Math.PI * 1.08, Math.PI * 1.92); context.stroke();
        }
        for (const [y, w, alpha] of [[196, 300, .34], [228, 360, .46], [258, 280, .56]] as const) {
            context.fillStyle = mix('brand-950', 'bg-overlay', .3, alpha);
            context.beginPath(); context.roundRect(900 - w / 2, y, w, 13, 7); context.fill();
        }
        for (const [x, y, s] of [[300, 110, 13], [360, 88, 10], [430, 124, 8], [180, 140, 9]] as const) {
            context.strokeStyle = color('bg-overlay', .85); context.lineWidth = 3; context.lineCap = 'round';
            context.beginPath(); context.arc(x - s / 2, y, s / 2, Math.PI * 1.15, Math.PI * 1.85); context.stroke();
            context.beginPath(); context.arc(x + s / 2, y, s / 2, Math.PI * 1.15, Math.PI * 1.85); context.stroke();
        }
        ridge(320, 96, mix('amethyst-500', 'bg-overlay', .68), color('brand-200', .65), .7);
        ridge(352, 72, mix('brand-950', 'bg-overlay', .35), color('brand-200', .55), 2.6);
        ridge(382, 46, color('bg-overlay'), color('brand-200', .45), 4.4);
        for (let x = 30; x < W; x += 64) {
            const h = 34 + rand() * 24;
            poly([[x, H - h], [x - 13, H], [x + 13, H]], color('bg-overlay'));
            poly([[x, H - h - 16], [x - 9, H - h + 16], [x + 9, H - h + 16]], color('bg-overlay'));
        }
    } else {
        sky(mix('brand-950', 'bg-overlay', .28), color('bg-overlay'));
        const nebula = ['amethyst-500', 'brand-800', 'brand-500', 'info'];
        for (let i = 0; i < 46; i++) glow(rand() * W, rand() * H, 70 + rand() * 140, nebula[i % nebula.length], .1 + rand() * .16);
        for (let i = 0; i < 900; i++) {
            const t = rand(), x = t * W;
            const y = 330 - t * 300 + (rand() + rand() + rand() - 1.5) * 46;
            if (y < 0 || y >= H) continue;
            const r = rand() < .12 ? 1.8 : 1;
            context.fillStyle = color('fg', .25 + rand() * .6);
            context.beginPath(); context.arc(x, y, r, 0, Math.PI * 2); context.fill();
        }
        stars(270, .9);
        const nodes: Array<[number, number]> = [[140, 292], [310, 186], [468, 248], [628, 118], [798, 196], [952, 92], [1104, 214], [1216, 118]];
        line(nodes, color('brand-300', .8), 3);
        line([nodes[1], nodes[3]], color('info', .45), 2);
        line([nodes[4], nodes[6]], color('info', .45), 2);
        for (const [x, y] of nodes) {
            glow(x, y, 52, 'brand-400', .55);
            context.fillStyle = color('brand-50'); context.beginPath(); context.arc(x, y, 7, 0, Math.PI * 2); context.fill();
            line([[x - 16, y], [x + 16, y]], color('brand-200', .9), 2);
            line([[x, y - 16], [x, y + 16]], color('brand-200', .9), 2);
        }
        glow(1130, 300, 130, 'brand-400', .4);
        context.fillStyle = color('brand-100'); context.beginPath(); context.arc(1130, 300, 38, 0, Math.PI * 2); context.fill();
        context.fillStyle = mix('brand-950', 'bg-overlay', .45); context.beginPath(); context.arc(1156, 286, 38, 0, Math.PI * 2); context.fill();
    }
    for (let i = 0; i < 2200; i++) {
        context.fillStyle = color(rand() < .5 ? 'fg' : 'bg-overlay', .02 + rand() * .04);
        context.fillRect(rand() * W, rand() * H, 1.3, 1.3);
    }
    const vignette = context.createRadialGradient(W / 2, H / 2, H * .42, W / 2, H / 2, W * .62);
    vignette.addColorStop(0, color('bg-overlay', 0)); vignette.addColorStop(1, color('bg-overlay', .5));
    context.fillStyle = vignette; context.fillRect(0, 0, W, H);
    const sheen = context.createLinearGradient(0, 0, W, 0);
    sheen.addColorStop(0, color('brand-200', 0)); sheen.addColorStop(.5, color('brand-200', .35)); sheen.addColorStop(1, color('brand-200', 0));
    context.fillStyle = sheen; context.fillRect(0, 0, W, 3);
    return encodeProfileImage(canvas);
}

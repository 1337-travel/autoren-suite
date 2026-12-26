import qrcode from 'qrcode-generator';
import { useEffect, useMemo, useRef, useState } from 'react';
import { t } from '../i18n';
import { toast } from '../store';

/** QR-Code als Vektorbild, immer dunkel auf Weiß, damit ihn jede Kamera liest. */
export function Qr({ text, size = 190 }: { text: string; size?: number }) {
  const [n, d] = useMemo(() => {
    const q = qrcode(0, 'M');
    q.addData(text);
    q.make();
    const n = q.getModuleCount();
    let d = '';
    for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) if (q.isDark(y, x)) d += `M${x + 4} ${y + 4}h1v1h-1z`;
    return [n + 8, d];
  }, [text]);
  return <svg role="img" aria-label={t('QR-Code')} width={size} height={size} viewBox={`0 0 ${n} ${n}`} shapeRendering="crispEdges" style={{ background: '#fff', borderRadius: 5 }}><path d={d} fill="#000" /></svg>;
}
async function decode(c: HTMLCanvasElement): Promise<string | null> {
  const { default: jsQR } = await import('jsqr');
  const i = c.getContext('2d', { willReadFrequently: true })!.getImageData(0, 0, c.width, c.height);
  return jsQR(i.data, i.width, i.height)?.data ?? null;
}
/** Verbindungscode mit der Kamera oder aus einem Bild lesen. */
export function QrRead({ on }: { on: (s: string) => void }) {
  const [cam, setCam] = useState(false);
  const video = useRef<HTMLVideoElement>(null);
  const take = useRef(on);
  take.current = on;
  useEffect(() => {
    if (!cam) return;
    let stream: MediaStream | null = null;
    let off = false;
    const c = document.createElement('canvas');
    void (async () => {
      try {
        stream = await navigator.mediaDevices.getUserMedia({ video: { facingMode: 'environment' } });
      } catch { setCam(false); return toast(t('Die Kamera ist nicht verfügbar. Du kannst den Code auch einfügen oder aus einem Bild lesen.'), 'fehler'); }
      if (off) return stream.getTracks().forEach((x) => x.stop());
      const v = video.current!;
      v.srcObject = stream;
      await v.play().catch(() => {});
      while (!off) {
        if (v.videoWidth) {
          const k = Math.min(1, 800 / v.videoWidth);
          c.width = v.videoWidth * k; c.height = v.videoHeight * k;
          c.getContext('2d', { willReadFrequently: true })!.drawImage(v, 0, 0, c.width, c.height);
          const s = await decode(c);
          if (s && !off) { take.current(s); setCam(false); return; }
        }
        await new Promise((r) => setTimeout(r, 180));
      }
    })();
    return () => { off = true; stream?.getTracks().forEach((x) => x.stop()); };
  }, [cam]);
  const image = async (f?: File) => {
    if (!f) return;
    try {
      const b = await createImageBitmap(f);
      const k = Math.min(1, 1400 / Math.max(b.width, b.height));
      const c = document.createElement('canvas');
      c.width = Math.round(b.width * k); c.height = Math.round(b.height * k);
      c.getContext('2d')!.drawImage(b, 0, 0, c.width, c.height);
      const s = await decode(c);
      s ? take.current(s) : toast(t('In diesem Bild ist kein QR-Code zu erkennen.'), 'fehler');
    } catch { toast(t('Das Bild kann nicht gelesen werden.'), 'fehler'); }
  };
  return <div className="stapel" style={{ gap: 8 }}>
    <div className="zeile"><button type="button" className="btn" onClick={() => setCam(!cam)}>{cam ? t('Kamera aus') : t('QR-Code mit der Kamera lesen')}</button><label className="btn">{t('Aus einem Bild lesen')}<input type="file" hidden accept="image/*" aria-label={t('Bild mit QR-Code')} onChange={(e) => { void image(e.target.files?.[0]); e.target.value = ''; }} /></label></div>
    {cam && <video ref={video} muted playsInline style={{ width: '100%', maxHeight: 280, objectFit: 'cover', borderRadius: 5, background: '#000' }} />}
  </div>;
}

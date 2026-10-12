import { useEffect, useState } from "react";
import { api } from "../api.js";
import { bytes } from "../format.js";
import { Badge, Card, CopyField } from "./ui.jsx";
import { Phone } from "./icons.jsx";

/** Beta: shown while phone receiving is on. QR to scan, the link, and what arrived. */
export default function PhonePanel() {
  const [state, setState] = useState(null);

  useEffect(() => {
    let timer;
    const tick = async () => {
      try {
        setState(await api.phone());
      } catch {
        /* keep the last state */
      }
      timer = setTimeout(tick, 2000);
    };
    tick();
    return () => clearTimeout(timer);
  }, []);

  if (!state?.running) return null;

  return (
    <Card className="p-5">
      <div className="flex items-center gap-2">
        <span className="flex h-9 w-9 items-center justify-center rounded-xl bg-white dark:bg-neutral-800">
          <Phone className="h-[18px] w-[18px]" />
        </span>
        <h2 className="text-[16px] font-semibold">Receive from phone</h2>
        <Badge tone="amber">Beta</Badge>
      </div>
      <div className="mt-4 grid gap-5 sm:grid-cols-[160px_minmax(0,1fr)]">
        <img
          src={`/api/beta/phone/qr.png?h=${encodeURIComponent(state.url)}`}
          alt="QR code that opens the phone upload page"
          className="h-40 w-40 rounded-2xl bg-white p-2"
        />
        <div className="min-w-0 space-y-3">
          <p className="text-[13.5px] leading-relaxed text-neutral-600 dark:text-neutral-400">
            Scan with the Offload phone app, or open the link in the phone's browser. Phone and computer need the same
            Wi-Fi. Clips land in your save folder.
          </p>
          <CopyField label="Phone link" value={state.url} secret />
          <p className="text-[12px] text-neutral-500">Pairing code {state.code}</p>
        </div>
      </div>
      {state.files?.length > 0 && (
        <ul className="mt-4 divide-y divide-neutral-200 rounded-2xl bg-white dark:divide-neutral-800 dark:bg-neutral-950">
          {state.files.slice(0, 8).map((f) => (
            <li key={f.id} className="flex items-center gap-3 px-4 py-2.5 text-[13px]">
              <span className="min-w-0 flex-1 truncate font-mono">{f.name}</span>
              <span className="tabular-nums text-neutral-500">{bytes(f.bytes)}</span>
              <Badge tone="green">Received</Badge>
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}

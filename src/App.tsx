import { useEffect, useState } from "react";
import type { FormEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Language, t } from "./i18n";

type Voucher = { code: string; batch_name: string; created_at: string };
type BatchResult = { batch_id: string; batch_name: string; count: number; vouchers: Voucher[] };

function isTauri() {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export default function App() {
  const [language, setLanguage] = useState<Language>("en");
  const [batchName, setBatchName] = useState("Walk-in customers");
  const [quantity, setQuantity] = useState(10);
  const [vouchers, setVouchers] = useState<Voucher[]>([]);
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const copy = t(language);

  async function refresh() {
    if (!isTauri()) return;
    try {
      setVouchers(await invoke<Voucher[]>("list_recent_vouchers"));
    } catch (error) {
      setNotice(String(error));
    }
  }

  useEffect(() => { void refresh(); }, []);

  async function generate(event: FormEvent) {
    event.preventDefault();
    if (!isTauri()) {
      setNotice("Run the desktop app to save vouchers to its local database.");
      return;
    }
    setBusy(true);
    setNotice("");
    try {
      const result = await invoke<BatchResult>("create_voucher_batch", {
        batchName: batchName.trim(),
        quantity
      });
      setNotice(`${copy.count}: ${result.count}`);
      await refresh();
    } catch (error) {
      setNotice(String(error));
    } finally {
      setBusy(false);
    }
  }

  return (
    <main className="shell">
      <aside className="rail">
        <div className="brand-mark">V</div>
        <div className="rail-label">OFFLINE DESK</div>
        <div className="rail-bottom">v0.1</div>
      </aside>
      <section className="workspace">
        <header className="topbar">
          <span className="breadcrumb">{copy.dashboard} <span>/</span> {copy.inventory}</span>
          <div className="language-switch" aria-label="Language">
            <button className={language === "en" ? "active" : ""} onClick={() => setLanguage("en")}>EN</button>
            <button className={language === "my" ? "active" : ""} onClick={() => setLanguage("my")}>မြန်မာ</button>
          </div>
        </header>
        <div className="content">
          <div className="hero">
            <div>
              <div className="eyebrow">{copy.eyebrow}</div>
              <h1>{copy.title}</h1>
              <p>{copy.subtitle}</p>
            </div>
            <div className="hero-orb" aria-hidden="true"><span>✦</span></div>
          </div>
          <div className="status-grid">
            <article className="status-card">
              <div className="status-icon">⌂</div>
              <div><span>{copy.local}</span><strong>{copy.localStatus}</strong></div>
              <i className="dot" />
            </article>
            <article className="status-card">
              <div className="status-icon muted">⌁</div>
              <div><span>{copy.router}</span><strong>{copy.routerStatus}</strong></div>
              <i className="dot neutral" />
            </article>
          </div>
          <div className="main-grid">
            <section className="panel create-panel">
              <div className="panel-heading">
                <div><div className="eyebrow">VOUCHER MANAGEMENT</div><h2>{copy.create}</h2></div>
                <span className="panel-index">01</span>
              </div>
              <form onSubmit={generate}>
                <label>{copy.batchName}
                  <input value={batchName} onChange={e => setBatchName(e.target.value)} maxLength={80} required />
                </label>
                <label>{copy.quantity}
                  <input type="number" min={1} max={500} value={quantity} onChange={e => setQuantity(Number(e.target.value))} required />
                </label>
                <button className="primary-button" disabled={busy}>{busy ? "…" : copy.generate}<span>↗</span></button>
              </form>
              {notice && <p className="notice" role="status">{notice}</p>}
              <p className="helper">{copy.note}</p>
            </section>
            <section className="panel list-panel">
              <div className="panel-heading">
                <div><div className="eyebrow">LOCAL STOCK</div><h2>{copy.recent}</h2></div>
                <span className="count-pill">{vouchers.length}</span>
              </div>
              {vouchers.length === 0 ? <div className="empty-state"><div className="empty-symbol">◇</div><p>{copy.empty}</p></div> :
                <div className="voucher-list">
                  {vouchers.map((voucher) => <div className="voucher-row" key={voucher.code}>
                    <code>{voucher.code}</code><span>{voucher.batch_name}</span>
                  </div>)}
                </div>}
            </section>
          </div>
          <footer>OFFLINE VOUCHER DESK <span>•</span> LOCAL-FIRST BY DESIGN</footer>
        </div>
      </section>
    </main>
  );
}

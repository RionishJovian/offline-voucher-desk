import { useEffect, useState } from "react";
import type { FormEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Language, t } from "./i18n";

type Voucher = { code: string; batch_name: string; created_at: string };
type BatchResult = { batch_id: string; batch_name: string; count: number; vouchers: Voucher[] };
type PlanType = "standard" | "vip" | "staff";
type VoucherPlan = {
  id: string; name: string; planType: PlanType; durationDays: number | null;
  downloadLimitBytes: number | null; uploadLimitBytes: number | null;
  deviceLimit: number; createdAt: string;
};

function isTauri() {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export default function App() {
  const [language, setLanguage] = useState<Language>("en");
  const [batchName, setBatchName] = useState("Walk-in customers");
  const [quantity, setQuantity] = useState(10);
  const [vouchers, setVouchers] = useState<Voucher[]>([]);
  const [plans, setPlans] = useState<VoucherPlan[]>([]);
  const [planName, setPlanName] = useState("Standard 2GB");
  const [planType, setPlanType] = useState<PlanType>("standard");
  const [durationDays, setDurationDays] = useState("");
  const [downloadGb, setDownloadGb] = useState("2");
  const [uploadGb, setUploadGb] = useState("2");
  const [deviceLimit, setDeviceLimit] = useState(1);
  const [notice, setNotice] = useState("");
  const [planNotice, setPlanNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const [planBusy, setPlanBusy] = useState(false);
  const copy = t(language);

  async function refresh() {
    if (!isTauri()) return;
    try {
      const [recent, savedPlans] = await Promise.all([
        invoke<Voucher[]>("list_recent_vouchers"),
        invoke<VoucherPlan[]>("list_voucher_plans")
      ]);
      setVouchers(recent);
      setPlans(savedPlans);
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
        batchName: batchName.trim(), quantity
      });
      setNotice(`${copy.count}: ${result.count}`);
      await refresh();
    } catch (error) {
      setNotice(String(error));
    } finally {
      setBusy(false);
    }
  }

  async function createPlan(event: FormEvent) {
    event.preventDefault();
    if (!isTauri()) {
      setPlanNotice("Run the desktop app to save plans to its local database.");
      return;
    }
    setPlanBusy(true);
    setPlanNotice("");
    try {
      const positiveNumber = (value: string) => value.trim() ? Number(value) : null;
      const download = planType === "standard" ? positiveNumber(downloadGb) : null;
      const upload = planType === "standard" ? positiveNumber(uploadGb) : null;
      if (planType === "standard" && (!download || !upload || download <= 0 || upload <= 0)) {
        throw new Error("Enter positive download and upload quotas for Standard plans.");
      }
      const duration = positiveNumber(durationDays);
      if (duration !== null && (!Number.isInteger(duration) || duration <= 0)) {
        throw new Error("Validity must be a positive whole number of days.");
      }
      await invoke<VoucherPlan>("create_voucher_plan", {
        input: {
          name: planName.trim(),
          planType,
          durationDays: duration,
          downloadLimitBytes: download === null ? null : Math.round(download * 1_000_000_000),
          uploadLimitBytes: upload === null ? null : Math.round(upload * 1_000_000_000),
          deviceLimit: planType === "standard" ? 1 : Math.max(2, deviceLimit),
          throttleKbps: null
        }
      });
      setPlanNotice("Plan saved locally.");
      await refresh();
    } catch (error) {
      setPlanNotice(String(error));
    } finally {
      setPlanBusy(false);
    }
  }

  function changePlanType(next: PlanType) {
    setPlanType(next);
    setDeviceLimit(next === "standard" ? 1 : 2);
    if (next === "standard") {
      setDownloadGb("2");
      setUploadGb("2");
    }
  }

  const formatQuota = (bytes: number | null) =>
    bytes === null ? "No quota" : `${(bytes / 1_000_000_000).toFixed(2)} GB`;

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
                  {vouchers.map(voucher => <div className="voucher-row" key={voucher.code}>
                    <code>{voucher.code}</code><span>{voucher.batch_name}</span>
                  </div>)}
                </div>}
            </section>
          </div>
          <section className="panel plans-panel">
            <div className="panel-heading">
              <div><div className="eyebrow">PRODUCT RULES</div><h2>Voucher plans</h2></div>
              <span className="count-pill">{plans.length} saved</span>
            </div>
            <form className="plan-form" onSubmit={createPlan}>
              <label>Plan name
                <input value={planName} onChange={e => setPlanName(e.target.value)} maxLength={60} required />
              </label>
              <label>Plan type
                <select value={planType} onChange={e => changePlanType(e.target.value as PlanType)}>
                  <option value="standard">Standard · one device</option>
                  <option value="vip">VIP · multi-device</option>
                  <option value="staff">Staff · multi-device</option>
                </select>
              </label>
              <label>Validity after first activation (days)
                <input type="number" min={1} step={1} placeholder="No calendar expiry" value={durationDays} onChange={e => setDurationDays(e.target.value)} />
              </label>
              {planType === "standard" && <>
                <label>Download quota (GB, decimal)
                  <input type="number" min="0.01" step="0.01" value={downloadGb} onChange={e => setDownloadGb(e.target.value)} required />
                </label>
                <label>Upload quota (GB, decimal)
                  <input type="number" min="0.01" step="0.01" value={uploadGb} onChange={e => setUploadGb(e.target.value)} required />
                </label>
              </>}
              {planType !== "standard" && <label>Allowed devices
                <input type="number" min={2} max={50} value={deviceLimit} onChange={e => setDeviceLimit(Number(e.target.value))} required />
              </label>}
              <button className="primary-button" disabled={planBusy}>{planBusy ? "Saving…" : "Save plan"}<span>↗</span></button>
            </form>
            {planNotice && <p className="notice" role="status">{planNotice}</p>}
            <p className="helper">GB uses decimal units (1 GB = 1,000,000,000 bytes). VIP and Staff plans have no byte quota. Expiry is stored as a plan rule; activation enforcement is not implemented yet.</p>
            <div className="plan-list">
              {plans.length === 0 ? <p className="empty-plans">No plans saved yet.</p> : plans.map(plan =>
                <article className="plan-row" key={plan.id}>
                  <div><strong>{plan.name}</strong><span>{plan.planType.toUpperCase()}</span></div>
                  <div className="plan-meta">
                    <small>{plan.durationDays ? `${plan.durationDays} days after activation` : "No calendar expiry"}</small>
                    <small>{formatQuota(plan.downloadLimitBytes)} ↓ / {formatQuota(plan.uploadLimitBytes)} ↑</small>
                    <small>{plan.deviceLimit} device{plan.deviceLimit === 1 ? "" : "s"}</small>
                  </div>
                </article>
              )}
            </div>
          </section>
          <footer>OFFLINE VOUCHER DESK <span>•</span> LOCAL-FIRST BY DESIGN</footer>
        </div>
      </section>
    </main>
  );
}

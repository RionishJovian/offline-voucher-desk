import { useEffect, useState } from "react";
import type { FormEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Language, t } from "./i18n";

type VoucherStatus = "available" | "sold" | "active" | "expired" | "disabled";
type Voucher = {
  code: string; batchName: string; planName: string | null;
  status: VoucherStatus; createdAt: string;
};
type BatchResult = { batchId: string; batchName: string; planId: string; count: number };
type BatchSummary = { id: string; name: string; planName: string | null; voucherCount: number; createdAt: string };
type PushSummary = { total: number; created: number; alreadyPresent: number; failed: number; unknown: number; notAttempted: number; stopped: string | null };
type RouterStatus = { confirmed: number; failed: number; unknown: number; executing: number };
type PortalSettings = { business: string; wifiName: string; support: string; infoLines: string[]; language: "en" | "my" | "both" };
type PlanType = "standard" | "vip" | "staff";
type SaleReceipt = { saleId: string; soldAt: string; voucherCount: number; totalAmount: number; paymentMethod: string; note: string | null; items: { voucherCode: string; unitPrice: number; batchName: string; planName: string | null }[] };
type SalesReport = { startDate: string; endDate: string; salesCount: number; voucherCount: number; revenue: number; daily: { period: string; salesCount: number; voucherCount: number; revenue: number }[]; payments: { paymentMethod: string; salesCount: number; revenue: number }[] };
type LegacyImportPreview = { batchCount: number; voucherCount: number; importableBatches: number; alreadyImportedBatches: number };
type LegacyImportSummary = { importedBatches: number; importedVouchers: number; skippedBatches: number };
function localDateInput() { const now = new Date(); return new Date(now.getTime() - now.getTimezoneOffset() * 60000).toISOString().slice(0, 10); }
type SalesOverview = { todayCount: number; todayTotal: number; recentSales: { saleId: string; soldAt: string; voucherCount: number; totalAmount: number; paymentMethod: string }[] };
type VoucherPlan = {
  id: string; name: string; planType: PlanType; durationDays: number | null;
  downloadLimitBytes: number | null; uploadLimitBytes: number | null;
  deviceLimit: number; createdAt: string;
};
const statuses: VoucherStatus[] = ["available", "sold", "active", "expired", "disabled"];

function isTauri() {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export default function App() {
  const [language, setLanguage] = useState<Language>("en");
  const [batchName, setBatchName] = useState("Walk-in customers");
  const [quantity, setQuantity] = useState(10);
  const [vouchers, setVouchers] = useState<Voucher[]>([]);
  const [plans, setPlans] = useState<VoucherPlan[]>([]);
  const [sales, setSales] = useState<SalesOverview>({ todayCount: 0, todayTotal: 0, recentSales: [] });
  const [receipt, setReceipt] = useState<SaleReceipt | null>(null);
  const [receiptFormat, setReceiptFormat] = useState<"a4" | "thermal">("a4");
  const [reportStart, setReportStart] = useState(localDateInput());
  const [reportEnd, setReportEnd] = useState(localDateInput());
  const [report, setReport] = useState<SalesReport | null>(null);
  const [reportBusy, setReportBusy] = useState(false);
  const [reportNotice, setReportNotice] = useState("");
  const [saleCodes, setSaleCodes] = useState("");
  const [salePrice, setSalePrice] = useState("0");
  const [paymentMethod, setPaymentMethod] = useState("cash");
  const [saleBusy, setSaleBusy] = useState(false);
  const [saleNotice, setSaleNotice] = useState("");
  const [selectedPlanId, setSelectedPlanId] = useState("");
  const [planName, setPlanName] = useState("Standard 2GB");
  const [planType, setPlanType] = useState<PlanType>("standard");
  const [durationDays, setDurationDays] = useState("");
  const [downloadGb, setDownloadGb] = useState("2");
  const [uploadGb, setUploadGb] = useState("2");
  const [deviceLimit, setDeviceLimit] = useState(1);
  const [search, setSearch] = useState("");
  const [statusFilter, setStatusFilter] = useState("all");
  const [notice, setNotice] = useState("");
  const [planNotice, setPlanNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const [planBusy, setPlanBusy] = useState(false);
  const [updatingCode, setUpdatingCode] = useState("");
  const [backupPassword, setBackupPassword] = useState("");
  const [backupConfirm, setBackupConfirm] = useState("");
  const [backupBusy, setBackupBusy] = useState(false);
  const [backupNotice, setBackupNotice] = useState("");
  const [legacyJson, setLegacyJson] = useState("");
  const [legacyPreview, setLegacyPreview] = useState<LegacyImportPreview | null>(null);
  const [legacyBusy, setLegacyBusy] = useState(false);
  const [legacyNotice, setLegacyNotice] = useState("");
  const [batches, setBatches] = useState<BatchSummary[]>([]);
  const [rscBatchId, setRscBatchId] = useState("");
  const [rscNotice, setRscNotice] = useState("");
  const [portal, setPortal] = useState<PortalSettings>({ business: "Guest Wi-Fi", wifiName: "", support: "", infoLines: [], language: "both" });
  const [portalInfoText, setPortalInfoText] = useState("");
  const [portalNotice, setPortalNotice] = useState("");
  const [routerHost, setRouterHost] = useState("");
  const [routerUser, setRouterUser] = useState("");
  const [routerFingerprint, setRouterFingerprint] = useState("");
  const [routerPassword, setRouterPassword] = useState("");
  const [routerBusy, setRouterBusy] = useState(false);
  const [routerNotice, setRouterNotice] = useState("");
  const [expired, setExpired] = useState<{ code: string; reason: string }[] | null>(null);
  const [hs, setHs] = useState({ name: "ovd-hotspot", interface: "", gatewayCidr: "10.5.50.1/24", dnsServers: "1.1.1.1,8.8.8.8", masquerade: true });
  const [hsPlan, setHsPlan] = useState<{ description: string }[] | null>(null);
  useEffect(() => setHsPlan(null), [hs]);
  const [pushSummary, setPushSummary] = useState<PushSummary | null>(null);
  const [routerStatus, setRouterStatus] = useState<RouterStatus | null>(null);
  const copy = t(language);
  const my = language === "my";

  async function refresh() {
    if (!isTauri()) return;
    try {
      const [rows, savedPlans, overview, savedBatches] = await Promise.all([
        invoke<Voucher[]>("list_vouchers", { status: statusFilter, search: search.trim() || null }),
        invoke<VoucherPlan[]>("list_voucher_plans"),
        invoke<SalesOverview>("get_sales_overview"),
        invoke<BatchSummary[]>("list_batches")
      ]);
      setBatches(savedBatches);
      setRscBatchId(current => current && savedBatches.some(b => b.id === current) ? current : savedBatches[0]?.id || "");
      setVouchers(rows);
      setPlans(savedPlans);
      setSales(overview);
      setSelectedPlanId(current => current || savedPlans[0]?.id || "");
    } catch (error) {
      setNotice(String(error));
    }
  }

  useEffect(() => { void refresh(); }, [search, statusFilter]);
  useEffect(() => {
    if (!isTauri()) return;
    invoke<{ host: string; username: string; fingerprint: string }>("get_router_settings")
      .then(r => { setRouterHost(r.host); setRouterUser(r.username); setRouterFingerprint(r.fingerprint); })
      .catch(() => {});
  }, []);
  useEffect(() => {
    if (!isTauri()) return;
    invoke<PortalSettings>("get_portal_settings")
      .then(p => { setPortal(p); setPortalInfoText(p.infoLines.join("\n")); })
      .catch(() => {});
  }, []);
  useEffect(() => {
    if (!isTauri() || !rscBatchId) { setRouterStatus(null); return; }
    invoke<RouterStatus>("router_batch_status", { batchId: rscBatchId }).then(setRouterStatus).catch(() => setRouterStatus(null));
  }, [rscBatchId, pushSummary]);

  async function routerAction(kind: "save" | "test" | "push") {
    if (!isTauri()) { setRouterNotice("Run the desktop app to connect to a router."); return; }
    setRouterBusy(true); setRouterNotice(""); if (kind === "push") setPushSummary(null);
    try {
      await invoke("save_router_settings", { settings: { host: routerHost.trim(), username: routerUser.trim(), fingerprint: routerFingerprint.trim() } });
      if (kind === "save") setRouterNotice("Connection details saved. The password is never saved.");
      if (kind === "test") setRouterNotice(await invoke<string>("test_router_connection", { password: routerPassword }));
      if (kind === "push") {
        if (!rscBatchId) throw new Error("Create a voucher batch first.");
        const batch = batches.find(b => b.id === rscBatchId);
        if (!window.confirm(`Add up to ${batch?.voucherCount ?? 0} HotSpot users to router ${routerHost.trim()}? Existing users with the same name are never overwritten.`)) return;
        setPushSummary(await invoke<PushSummary>("push_batch_to_router", { batchId: rscBatchId, password: routerPassword }));
      }
    } catch (error) {
      setRouterNotice(String(error));
    } finally {
      setRouterBusy(false);
    }
  }

  async function generate(event: FormEvent) {
    event.preventDefault();
    if (!isTauri()) {
      setNotice("Run the desktop app to save vouchers to its local database.");
      return;
    }
    if (!selectedPlanId) {
      setNotice("Create or select a voucher plan first.");
      return;
    }
    setBusy(true);
    setNotice("");
    try {
      const result = await invoke<BatchResult>("create_voucher_batch", {
        batchName: batchName.trim(), planId: selectedPlanId, quantity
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
      const saved = await invoke<VoucherPlan>("create_voucher_plan", {
        input: {
          name: planName.trim(), planType, durationDays: duration,
          downloadLimitBytes: download === null ? null : Math.round(download * 1_000_000_000),
          uploadLimitBytes: upload === null ? null : Math.round(upload * 1_000_000_000),
          deviceLimit: planType === "standard" ? 1 : Math.max(2, deviceLimit),
          throttleKbps: null
        }
      });
      setSelectedPlanId(saved.id);
      setPlanNotice("Plan saved locally.");
      await refresh();
    } catch (error) {
      setPlanNotice(String(error));
    } finally {
      setPlanBusy(false);
    }
  }

  async function changeStatus(code: string, status: VoucherStatus) {
    setUpdatingCode(code);
    setNotice("");
    try {
      await invoke("set_voucher_status", {
        code, status, note: "Manually changed in local voucher inventory"
      });
      await refresh();
      setNotice(`Voucher ${code} updated to ${status}.`);
    } catch (error) {
      setNotice(String(error));
    } finally {
      setUpdatingCode("");
    }
  }


  async function recordSale(event: FormEvent) {
    event.preventDefault();
    if (!isTauri()) { setSaleNotice("Run the desktop app to record sales."); return; }
    const codes = saleCodes.split(/[\s,;]+/).map(code => code.trim()).filter(Boolean);
    const price = Number(salePrice);
    if (!codes.length || !Number.isSafeInteger(price) || price < 0) {
      setSaleNotice("Enter voucher codes and a whole-number price in MMK."); return;
    }
    setSaleBusy(true); setSaleNotice("");
    try {
      const result = await invoke<{ voucherCount: number; totalAmount: number }>("create_sale", {
        input: { voucherCodes: codes, unitPrice: price, paymentMethod, note: null }
      });
      setSaleCodes("");
      setSaleNotice(`Recorded ${result.voucherCount} voucher(s). Total: ${result.totalAmount.toLocaleString()} MMK.`);
      await refresh();
    } catch (error) { setSaleNotice(String(error)); }
    finally { setSaleBusy(false); }
  }



  async function loadSalesReport() {
    if (!isTauri()) { setReportNotice("Run the desktop app to view saved sales reports."); return; }
    setReportBusy(true); setReportNotice("");
    try {
      const result = await invoke<SalesReport>("get_sales_report", { startDate: reportStart, endDate: reportEnd });
      setReport(result);
    } catch (error) { setReportNotice(String(error)); }
    finally { setReportBusy(false); }
  }

  function exportSalesReport() {
    if (!report) return;
    const rows = [
      ["Date", "Sales", "Vouchers", "Revenue (MMK)"],
      ...report.daily.map(row => [row.period, String(row.salesCount), String(row.voucherCount), String(row.revenue)]),
      [],
      ["Payment method", "Sales", "Revenue (MMK)"],
      ...report.payments.map(row => [row.paymentMethod, String(row.salesCount), String(row.revenue)])
    ];
    const csv = rows.map(row => row.map(value => {
      const safe = String(value ?? "");
      return '"' + safe.replace(/"/g, '""') + '"';
    }).join(",")).join("\r\n");
    const url = URL.createObjectURL(new Blob(["\uFEFF", csv], { type: "text/csv;charset=utf-8" }));
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = `sales-report-${report.startDate}-to-${report.endDate}.csv`;
    anchor.click();
    URL.revokeObjectURL(url);
  }


  const BACKUP_MAGIC = new TextEncoder().encode("OVDBAK01");
  const BACKUP_ITERATIONS = 600_000;

  async function deriveBackupKey(password: string, salt: Uint8Array) {
    const material = await window.crypto.subtle.importKey(
      "raw", new TextEncoder().encode(password), "PBKDF2", false, ["deriveKey"]
    );
    return window.crypto.subtle.deriveKey(
      { name: "PBKDF2", salt, iterations: BACKUP_ITERATIONS, hash: "SHA-256" },
      material, { name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]
    );
  }

  function backupHeader(salt: Uint8Array, nonce: Uint8Array) {
    const header = new Uint8Array(36);
    header.set(BACKUP_MAGIC, 0);
    header.set(salt, 8);
    header.set(nonce, 24);
    return header;
  }

  function currentPortal(): PortalSettings {
    return { ...portal, infoLines: portalInfoText.split("\n").map(l => l.trim()).filter(Boolean) };
  }

  async function portalAction(kind: "save" | "login" | "preview" | "upload") {
    if (!isTauri()) { setPortalNotice("Run the desktop app to export portal pages."); return; }
    try {
      const saved = await invoke<PortalSettings>("save_portal_settings", { settings: currentPortal() });
      setPortal(saved); setPortalInfoText(saved.infoLines.join("\n"));
      if (kind === "save") { setPortalNotice("Portal details saved."); return; }
      if (kind === "upload") {
        setPortalNotice("Uploading…");
        setPortalNotice(await invoke<string>("upload_portal_to_router", { settings: saved, password: routerPassword }));
        return;
      }
      const page = await invoke<string>("export_portal_page", { settings: saved, preview: kind === "preview" });
      const url = URL.createObjectURL(new Blob([page], { type: "text/html" }));
      const anchor = document.createElement("a");
      anchor.href = url;
      anchor.download = kind === "preview" ? "preview.html" : "login.html";
      anchor.click();
      window.setTimeout(() => URL.revokeObjectURL(url), 1500);
      setPortalNotice(kind === "preview"
        ? "preview.html saved. Open it in a browser to review the design; it does not connect to a router."
        : "login.html saved. Back up the router's HotSpot HTML folder first, then upload this file and keep the router's md5.js.");
    } catch (error) {
      setPortalNotice(String(error));
    }
  }

  async function cleanupAction(kind: "scan" | "remove") {
    if (!isTauri()) { setRouterNotice("Run the desktop app to clean up the router."); return; }
    setRouterBusy(true); setRouterNotice("");
    try {
      if (kind === "scan") {
        const found = await invoke<{ code: string; reason: string }[]>("scan_expired_on_router", { password: routerPassword });
        setExpired(found);
        setRouterNotice(found.length ? `${found.length} used-up voucher(s) found. Nothing has been removed yet.` : "No used-up vouchers found on the router.");
      } else if (expired?.length) {
        const r = await invoke<{ removed: number; skippedNotExpired: number; failed: number; stopped?: string }>("remove_expired_from_router", { codes: expired.map(e => e.code), password: routerPassword });
        setExpired(null);
        setRouterNotice(`Removed ${r.removed}, skipped ${r.skippedNotExpired}, failed ${r.failed}.${r.stopped ? ` ${r.stopped}` : ""}`);
      }
    } catch (error) { setRouterNotice(String(error)); } finally { setRouterBusy(false); }
  }

  async function hotspotAction(kind: "plan" | "apply") {
    if (!isTauri()) { setRouterNotice("Run the desktop app to set up the HotSpot."); return; }
    setRouterBusy(true); setRouterNotice("");
    try {
      if (kind === "plan") {
        setHsPlan(await invoke<{ description: string }[]>("plan_hotspot_setup", { input: hs, password: routerPassword }));
        setRouterNotice("Review the steps below. Nothing has been changed yet.");
      } else {
        const r = await invoke<{ created: number; rolledBack: number; error?: string }>("apply_hotspot_setup", { input: hs, password: routerPassword });
        setHsPlan(null);
        setRouterNotice(r.error ? `Setup stopped: ${r.error}` : `HotSpot created (${r.created} items). Next: upload the login page, then push vouchers.`);
      }
    } catch (error) { setRouterNotice(String(error)); setHsPlan(null); } finally { setRouterBusy(false); }
  }

  async function downloadRsc() {
    if (!isTauri()) { setRscNotice("Run the desktop app to export a router script."); return; }
    if (!rscBatchId) { setRscNotice("Create a voucher batch first."); return; }
    try {
      const script = await invoke<string>("export_batch_rsc", { batchId: rscBatchId });
      const batch = batches.find(b => b.id === rscBatchId);
      const url = URL.createObjectURL(new Blob([script], { type: "text/plain" }));
      const anchor = document.createElement("a");
      anchor.href = url;
      anchor.download = `hotspot-users-${(batch?.name || "batch").replace(/[^A-Za-z0-9_-]+/g, "-")}.rsc`;
      anchor.click();
      window.setTimeout(() => URL.revokeObjectURL(url), 1500);
      setRscNotice("Script saved. Paste it into WinBox \u2192 New Terminal, or upload it and run /import. Check one user on the router before selling.");
    } catch (error) {
      setRscNotice(String(error));
    }
  }

  async function createEncryptedBackup() {
    if (!isTauri()) { setBackupNotice("Run the desktop app to create a backup."); return; }
    if (backupPassword.length < 12) { setBackupNotice("Use a backup password with at least 12 characters."); return; }
    if (backupPassword !== backupConfirm) { setBackupNotice("The password confirmation does not match."); return; }
    setBackupBusy(true); setBackupNotice("");
    let snapshot: number[] = [];
    try {
      snapshot = await invoke<number[]>("export_database_snapshot");
      const plain = new Uint8Array(snapshot);
      const salt = window.crypto.getRandomValues(new Uint8Array(16));
      const nonce = window.crypto.getRandomValues(new Uint8Array(12));
      const header = backupHeader(salt, nonce);
      const key = await deriveBackupKey(backupPassword, salt);
      const encrypted = await window.crypto.subtle.encrypt(
        { name: "AES-GCM", iv: nonce, additionalData: header, tagLength: 128 }, key, plain
      );
      const output = new Uint8Array(header.length + encrypted.byteLength);
      output.set(header, 0);
      output.set(new Uint8Array(encrypted), header.length);
      const url = URL.createObjectURL(new Blob([output], { type: "application/octet-stream" }));
      const anchor = document.createElement("a");
      anchor.href = url;
      anchor.download = "offline-voucher-desk-backup.ovdbak";
      anchor.click();
      window.setTimeout(() => URL.revokeObjectURL(url), 1500);
      plain.fill(0);
      snapshot.fill(0);
      setBackupNotice("Encrypted backup created. Keep the file and password in separate safe places.");
    } catch (error) {
      snapshot.fill(0);
      setBackupNotice(String(error));
    } finally {
      setBackupPassword(""); setBackupConfirm(""); setBackupBusy(false);
    }
  }

  async function restoreEncryptedBackup(file?: File) {
    if (!file) return;
    if (!isTauri()) { setBackupNotice("Run the desktop app to restore a backup."); return; }
    if (backupPassword.length < 12) { setBackupNotice("Enter the backup password (at least 12 characters)."); return; }
    if (!window.confirm("Restore replaces the current local database. Continue only if you have a current backup.")) return;
    setBackupBusy(true); setBackupNotice("");
    let plain: Uint8Array | null = null;
    try {
      const input = new Uint8Array(await file.arrayBuffer());
      if (input.length < 64 || new TextDecoder().decode(input.slice(0, 8)) !== "OVDBAK01") {
        throw new Error("This is not a supported Offline Voucher Desk backup.");
      }
      const header = input.slice(0, 36);
      const salt = input.slice(8, 24);
      const nonce = input.slice(24, 36);
      const key = await deriveBackupKey(backupPassword, salt);
      let decrypted: ArrayBuffer;
      try {
        decrypted = await window.crypto.subtle.decrypt(
          { name: "AES-GCM", iv: nonce, additionalData: header, tagLength: 128 },
          key, input.slice(36)
        );
      } catch {
        throw new Error("Backup password is incorrect or the file has been damaged.");
      }
      plain = new Uint8Array(decrypted);
      await invoke("restore_database_snapshot", { snapshot: Array.from(plain) });
      plain.fill(0);
      plain = null;
      await refresh();
      setReport(null);
      setBackupNotice("Backup restored successfully. The previous local database was replaced.");
    } catch (error) {
      plain?.fill(0);
      setBackupNotice(String(error));
    } finally {
      setBackupPassword(""); setBackupConfirm(""); setBackupBusy(false);
    }
  }


  async function selectLegacyBackup(file?: File) {
    if (!file) return;
    setLegacyPreview(null); setLegacyJson(""); setLegacyNotice("");
    if (file.size > 5_000_000) {
      setLegacyNotice("Legacy JSON backup exceeds the original app's 5 MB limit.");
      return;
    }
    try {
      const json = await file.text();
      const preview = await invoke<LegacyImportPreview>("preview_legacy_import", { backupJson: json });
      setLegacyJson(json);
      setLegacyPreview(preview);
      setLegacyNotice("Backup validated. Review the import summary before continuing.");
    } catch (error) {
      setLegacyNotice(String(error));
    }
  }

  async function importLegacyBackup() {
    if (!legacyJson || !legacyPreview) return;
    if (!window.confirm("Import these batches into this PC? Existing batches will be skipped. Voucher codes that conflict with other batches will stop the import.")) return;
    setLegacyBusy(true); setLegacyNotice("");
    try {
      const result = await invoke<LegacyImportSummary>("import_legacy_backup", { backupJson: legacyJson });
      setLegacyJson(""); setLegacyPreview(null);
      await refresh();
      setLegacyNotice("Import complete: " + result.importedBatches + " batch(es), " + result.importedVouchers + " voucher(s) added; " + result.skippedBatches + " existing batch(es) skipped.");
    } catch (error) {
      setLegacyNotice(String(error));
    } finally {
      setLegacyBusy(false);
    }
  }

  async function openReceipt(saleId: string) {
    try {
      const detail = await invoke<SaleReceipt>("get_sale_receipt", { saleId });
      setReceipt(detail);
    } catch (error) {
      setSaleNotice(String(error));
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
  const labelStatus = (status: string) => my
    ? ({ available: "ရရှိနိုင်", sold: "ရောင်းပြီး", active: "အသုံးပြုနေ", expired: "သက်တမ်းကုန်", disabled: "ပိတ်ထား" } as Record<string, string>)[status]
    : status.charAt(0).toUpperCase() + status.slice(1);

  return (
    <main className="shell">
      <aside className="rail">
        <div className="brand-mark">V</div>
        <div className="rail-label">OFFLINE DESK</div>
        <div className="rail-bottom">v0.2</div>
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
                <label>{my ? "Voucher အစီအစဉ်" : "Voucher plan"}
                  <select value={selectedPlanId} onChange={e => setSelectedPlanId(e.target.value)} required>
                    <option value="" disabled>{my ? "အစီအစဉ်ရွေးပါ" : "Select a saved plan"}</option>
                    {plans.map(plan => <option key={plan.id} value={plan.id}>{plan.name} · {plan.planType.toUpperCase()}</option>)}
                  </select>
                </label>
                <label>{copy.quantity}
                  <input type="number" min={1} max={500} value={quantity} onChange={e => setQuantity(Number(e.target.value))} required />
                </label>
                <button className="primary-button" disabled={busy || plans.length === 0}>
                  {busy ? "…" : copy.generate}<span>↗</span>
                </button>
              </form>
              {plans.length === 0 && <p className="helper">{my ? "Voucher များမဖန်တီးမီ အောက်တွင် Plan တစ်ခုဖန်တီးပါ။" : "Create a plan below before generating vouchers."}</p>}
              {notice && <p className="notice" role="status">{notice}</p>}
              <p className="helper">{copy.note}</p>
            </section>
            <section className="panel list-panel">
              <div className="panel-heading">
                <div><div className="eyebrow">LOCAL STOCK</div><h2>{my ? "Voucher စာရင်း" : "Voucher inventory"}</h2></div>
                <span className="count-pill">{vouchers.length} / 5,000</span>
              </div>
              <div className="inventory-toolbar">
                <input aria-label="Search vouchers" placeholder={my ? "ကုဒ်၊ အုပ်စု သို့မဟုတ် Plan ရှာရန်" : "Search code, batch or plan"} value={search} onChange={e => setSearch(e.target.value)} />
                <select aria-label="Filter by status" value={statusFilter} onChange={e => setStatusFilter(e.target.value)}>
                  <option value="all">{my ? "အခြေအနေအားလုံး" : "All statuses"}</option>
                  {statuses.map(status => <option key={status} value={status}>{labelStatus(status)}</option>)}
                </select>
              </div>
              {vouchers.length === 0 ? <div className="empty-state"><div className="empty-symbol">◇</div><p>{my ? "ကိုက်ညီသော Voucher မရှိပါ။" : "No matching vouchers found."}</p></div> :
                <div className="voucher-list inventory-list">
                  {vouchers.map(voucher => <div className="inventory-row" key={voucher.code}>
                    <div className="inventory-main">
                      <code>{voucher.code}</code>
                      <span>{voucher.batchName} · {voucher.planName || (my ? "Plan မရှိ" : "Legacy / no plan")}</span>
                    </div>
                    <select
                      aria-label={`Status for voucher ${voucher.code}`}
                      className={`status-select status-${voucher.status}`}
                      value={voucher.status}
                      disabled={updatingCode === voucher.code}
                      onChange={e => void changeStatus(voucher.code, e.target.value as VoucherStatus)}
                    >
                      {statuses.map(status => <option key={status} value={status}>{labelStatus(status)}</option>)}
                    </select>
                  </div>)}
                </div>}
              <p className="helper">{my ? "အခြေအနေပြောင်းလဲမှုတိုင်းကို စက်တွင်းမှတ်တမ်းတွင် သိမ်းဆည်းသည်။" : "Manual status changes are recorded in the local audit history. This does not change router state."}</p>
            </section>
          </div>

          <section className="panel sales-panel">
            <div className="panel-heading">
              <div><div className="eyebrow">COUNTER OPERATIONS</div><h2>Record a sale</h2></div>
              <span className="count-pill">Today · {sales.todayCount} sales</span>
            </div>
            <div className="sales-totals">
              <span>Today's revenue</span><strong>{sales.todayTotal.toLocaleString()} MMK</strong>
            </div>
            <form className="sale-form" onSubmit={recordSale}>
              <label>Voucher codes
                <textarea value={saleCodes} onChange={e => setSaleCodes(e.target.value)} placeholder="Enter codes separated by spaces, commas or new lines" rows={3} required />
              </label>
              <div className="sale-fields">
                <label>Price per voucher (MMK)
                  <input type="number" min="0" step="1" value={salePrice} onChange={e => setSalePrice(e.target.value)} required />
                </label>
                <label>Payment method
                  <select value={paymentMethod} onChange={e => setPaymentMethod(e.target.value)}>
                    <option value="cash">Cash</option><option value="mobile">Mobile payment</option><option value="other">Other</option>
                  </select>
                </label>
              </div>
              <button className="primary-button" disabled={saleBusy}>{saleBusy ? "Recording…" : "Record sale"}<span>↗</span></button>
            </form>
            {saleNotice && <p className="notice" role="status">{saleNotice}</p>}
            <p className="helper">Only available vouchers can be sold. Each sale is saved locally and updates inventory to Sold in one database transaction. This does not activate a voucher on the router.</p>
            <div className="recent-sales">
              <strong>Recent sales</strong>
              {sales.recentSales.length === 0 ? <p className="empty-plans">No sales recorded yet.</p> : sales.recentSales.map(sale =>
                <div className="sale-row" key={sale.saleId}>
                  <span>{sale.voucherCount} voucher(s) · {sale.paymentMethod}</span>
                  <strong>{sale.totalAmount.toLocaleString()} MMK</strong>
                  <button type="button" className="text-button" onClick={() => void openReceipt(sale.saleId)}>Receipt / Print</button>
                </div>
              )}
            </div>
          </section>



          <section className="panel report-panel">
            <div className="panel-heading">
              <div><div className="eyebrow">BUSINESS OVERVIEW</div><h2>Sales reports</h2></div>
              <span className="count-pill">Up to 367 days</span>
            </div>
            <div className="report-filters">
              <label>From <input type="date" value={reportStart} max={reportEnd} onChange={e => setReportStart(e.target.value)} /></label>
              <label>To <input type="date" value={reportEnd} min={reportStart} onChange={e => setReportEnd(e.target.value)} /></label>
              <button type="button" className="primary-button" disabled={reportBusy} onClick={() => void loadSalesReport()}>{reportBusy ? "Loading…" : "Generate report"}</button>
            </div>
            {reportNotice && <p className="notice" role="status">{reportNotice}</p>}
            {report && <>
              <div className="report-summary">
                <article><span>Revenue</span><strong>{report.revenue.toLocaleString()} MMK</strong></article>
                <article><span>Sales</span><strong>{report.salesCount.toLocaleString()}</strong></article>
                <article><span>Vouchers sold</span><strong>{report.voucherCount.toLocaleString()}</strong></article>
              </div>
              <div className="report-columns">
                <div><strong>Daily performance</strong>
                  {report.daily.length === 0 ? <p className="empty-plans">No sales in this period.</p> : <div className="report-table">
                    <div className="report-head"><span>Date</span><span>Sales</span><span>Vouchers</span><span>Revenue</span></div>
                    {report.daily.map(row => <div className="report-row" key={row.period}><span>{row.period}</span><span>{row.salesCount}</span><span>{row.voucherCount}</span><strong>{row.revenue.toLocaleString()}</strong></div>)}
                  </div>}
                </div>
                <div><strong>Payment methods</strong>
                  {report.payments.length === 0 ? <p className="empty-plans">No payment data.</p> : report.payments.map(row => <div className="payment-row" key={row.paymentMethod}><span>{row.paymentMethod.toUpperCase()} · {row.salesCount} sales</span><strong>{row.revenue.toLocaleString()} MMK</strong></div>)}
                </div>
              </div>
              <button type="button" className="secondary-button" onClick={exportSalesReport}>Export CSV</button>
            </>}
            <p className="helper">Reports use locally recorded sales and the computer's local calendar date. They do not represent router traffic or online payments.</p>
          </section>


          <section className="panel router-script-panel">
            <div className="panel-heading">
              <div><div className="eyebrow">ROUTER</div><h2>{my ? "Router script" : "Router script (.rsc)"}</h2></div>
            </div>
            <div className="inventory-toolbar">
              <select value={rscBatchId} onChange={e => setRscBatchId(e.target.value)} aria-label="Batch">
                {batches.length === 0 && <option value="">No batches yet</option>}
                {batches.map(b => <option key={b.id} value={b.id}>{b.name} · {b.planName ?? "no plan"} · {b.voucherCount}</option>)}
              </select>
              <button type="button" className="primary-button" onClick={() => void downloadRsc()}>Download .rsc</button>
            </div>
            <p className="helper">Adds each voucher as a HotSpot user (code = username = password) with its plan's profile, uptime and quota. Time limit is cumulative connected time, not expiry after first login. The app does not talk to the router yet.</p>
            {rscNotice && <p className="notice">{rscNotice}</p>}
            <div className="router-connect">
              <div className="eyebrow">DIRECT PUSH (EXPERIMENTAL, NOT TESTED ON REAL ROUTEROS)</div>
              <div className="inventory-toolbar">
                <input placeholder="Router address, e.g. 192.168.88.1" value={routerHost} onChange={e => setRouterHost(e.target.value)} aria-label="Router address" />
                <input placeholder="Username" value={routerUser} onChange={e => setRouterUser(e.target.value)} aria-label="Router username" autoComplete="off" />
              </div>
              <div className="inventory-toolbar">
                <input placeholder="Certificate SHA-256 fingerprint" value={routerFingerprint} onChange={e => setRouterFingerprint(e.target.value)} aria-label="Certificate fingerprint" />
                <input type="password" placeholder="Password (not saved)" value={routerPassword} onChange={e => setRouterPassword(e.target.value)} aria-label="Router password" autoComplete="off" />
              </div>
              <div className="inventory-toolbar">
                <button type="button" className="primary-button" disabled={routerBusy} onClick={() => void routerAction("save")}>Save details</button>
                <button type="button" className="primary-button" disabled={routerBusy} onClick={() => void routerAction("test")}>Test connection</button>
              </div>
              <button type="button" className="primary-button" disabled={routerBusy || !rscBatchId} onClick={() => void routerAction("push")}>Push selected batch to router</button>
              <p className="helper">Connects over HTTPS only (REST API, RouterOS 7) and trusts only the certificate with this fingerprint. Each user is read back to verify. If the connection drops mid-write the voucher is marked unknown; run the push again to reconcile. Use a router account with only the permissions it needs.</p>
              <div className="inventory-toolbar">
                <button type="button" className="primary-button" disabled={routerBusy} onClick={() => void cleanupAction("scan")}>Scan for used-up vouchers</button>
                <button type="button" className="primary-button" disabled={routerBusy || !expired?.length} onClick={() => { if (window.confirm(`Remove ${expired?.length} used-up voucher(s) from the router? They will be marked expired here. Sales records are kept.`)) void cleanupAction("remove"); }}>Remove from router</button>
              </div>
              {expired && expired.length > 0 && <p className="helper">{expired.slice(0, 30).map(e => `${e.code} (${e.reason})`).join(", ")}{expired.length > 30 ? ` … and ${expired.length - 30} more` : ""}</p>}
              <div className="inventory-toolbar">
                <input placeholder="Name" value={hs.name} onChange={e => setHs({ ...hs, name: e.target.value })} aria-label="HotSpot name" />
                <input placeholder="LAN interface (e.g. bridge-lan)" value={hs.interface} onChange={e => setHs({ ...hs, interface: e.target.value })} aria-label="HotSpot interface" />
              </div>
              <div className="inventory-toolbar">
                <input placeholder="Router address, first host (10.5.50.1/24)" value={hs.gatewayCidr} onChange={e => setHs({ ...hs, gatewayCidr: e.target.value })} aria-label="HotSpot gateway address" />
                <input placeholder="DNS servers" value={hs.dnsServers} onChange={e => setHs({ ...hs, dnsServers: e.target.value })} aria-label="DNS servers" />
              </div>
              <label className="helper"><input type="checkbox" checked={hs.masquerade} onChange={e => setHs({ ...hs, masquerade: e.target.checked })} /> Add a masquerade rule so these clients reach the internet</label>
              <div className="inventory-toolbar">
                <button type="button" className="primary-button" disabled={routerBusy} onClick={() => void hotspotAction("plan")}>Preview HotSpot setup</button>
                <button type="button" className="primary-button" disabled={routerBusy || !hsPlan} onClick={() => { if (window.confirm(`Create the HotSpot on "${hs.interface}"? This changes the router and clients on that interface will see the login page. Do not use your WAN or management interface.`)) void hotspotAction("apply"); }}>Create on router</button>
              </div>
              {hsPlan && <ol className="helper">{hsPlan.map((st, n) => <li key={n}>{st.description}</li>)}</ol>}
              <p className="helper">Setup only adds new items (tagged offline-voucher-desk) and refuses if the interface already has a HotSpot or the network overlaps one the router uses. If a step is refused, what it created is removed. Edit the fields after previewing and preview again before creating. Not yet tested on a real router.</p>
              <p className="helper">Cleanup only touches router users that match a voucher in this app and have reached their time or data limit. It runs when you press it; the app does not clean in the background. Not yet tested on a real router.</p>
              {routerNotice && <p className="notice">{routerNotice}</p>}
              {pushSummary && <p className="notice">{`Created ${pushSummary.created}, already on router ${pushSummary.alreadyPresent}, failed ${pushSummary.failed}, unknown ${pushSummary.unknown}, not attempted ${pushSummary.notAttempted}.`}{pushSummary.stopped ? ` ${pushSummary.stopped}` : ""}</p>}
              {routerStatus && (routerStatus.confirmed + routerStatus.failed + routerStatus.unknown + routerStatus.executing > 0) && <p className="helper">{`Router state for this batch: ${routerStatus.confirmed} confirmed, ${routerStatus.failed} failed, ${routerStatus.unknown} unknown${routerStatus.executing ? `, ${routerStatus.executing} interrupted` : ""}. Local status is not proof of router state.`}</p>}
            </div>
          </section>
          <section className="panel portal-panel">
            <div className="panel-heading">
              <div><div className="eyebrow">CAPTIVE PORTAL</div><h2>{my ? "Login စာမျက်နှာ" : "HotSpot login page"}</h2></div>
            </div>
            <div className="inventory-toolbar">
              <input placeholder="Business name" maxLength={60} value={portal.business} onChange={e => setPortal({ ...portal, business: e.target.value })} aria-label="Business name" />
              <input placeholder="Wi-Fi name (optional)" maxLength={60} value={portal.wifiName} onChange={e => setPortal({ ...portal, wifiName: e.target.value })} aria-label="Wi-Fi name" />
            </div>
            <div className="inventory-toolbar">
              <input placeholder="Support contact (optional)" maxLength={80} value={portal.support} onChange={e => setPortal({ ...portal, support: e.target.value })} aria-label="Support contact" />
              <select value={portal.language} onChange={e => setPortal({ ...portal, language: e.target.value as PortalSettings["language"] })} aria-label="Portal language">
                <option value="both">English + Burmese</option><option value="en">English</option><option value="my">Burmese</option>
              </select>
            </div>
            <textarea rows={4} placeholder="Information lines, one per line (max 5). Only state rules you have verified on your router." value={portalInfoText} onChange={e => setPortalInfoText(e.target.value)} aria-label="Information lines" style={{ width: "100%", padding: 10, font: "inherit", fontSize: 12, border: "1px solid #dfe6de", borderRadius: 8 }} />
            <div className="inventory-toolbar">
              <button type="button" className="primary-button" onClick={() => void portalAction("preview")}>Download preview.html</button>
              <button type="button" className="primary-button" onClick={() => void portalAction("login")}>Download login.html</button>
            </div>
            <button type="button" className="primary-button" onClick={() => void portalAction("upload")}>Upload login.html to router</button>
            <button type="button" className="primary-button" onClick={() => void portalAction("save")}>Save details</button>
            <p className="helper">Upload login.html to the router's HotSpot HTML folder (back it up first) and keep the router's own md5.js. The background image is built into the page. The page turns the typed code to capital letters before login. Burmese wording should be reviewed by a native speaker. Upload uses the connection above (enter the password there); it only replaces an existing login.html, so run the router's HotSpot setup first. If the old page was not made by this app, its copy is kept in the app. Not yet tested on a real router.</p>
            {portalNotice && <p className="notice">{portalNotice}</p>}
          </section>
          <section className="panel backup-panel">
            <div className="panel-heading">
              <div><div className="eyebrow">DATA PROTECTION</div><h2>Encrypted backup & restore</h2></div>
              <span className="count-pill">AES-256-GCM</span>
            </div>
            <p className="helper">Back up your plans, voucher inventory, sales and receipts to an encrypted file. Use a unique password of at least 12 characters. The password is never saved by this app.</p>
            <div className="backup-fields">
              <label>Backup password
                <input type="password" autoComplete="new-password" minLength={12} value={backupPassword} onChange={e => setBackupPassword(e.target.value)} placeholder="At least 12 characters" />
              </label>
              <label>Confirm password
                <input type="password" autoComplete="new-password" minLength={12} value={backupConfirm} onChange={e => setBackupConfirm(e.target.value)} placeholder="Re-enter password" />
              </label>
            </div>
            <div className="backup-actions">
              <button type="button" className="primary-button" disabled={backupBusy || backupPassword.length < 12 || backupPassword !== backupConfirm} onClick={() => void createEncryptedBackup()}>
                {backupBusy ? "Working…" : "Create encrypted backup"}
              </button>
              <label className="secondary-button file-button">
                Restore from backup
                <input type="file" accept=".ovdbak,application/octet-stream" disabled={backupBusy || backupPassword.length < 12} onChange={e => { const file = e.currentTarget.files?.[0]; void restoreEncryptedBackup(file); e.currentTarget.value = ""; }} />
              </label>
            </div>
            {backupNotice && <p className="notice" role="status">{backupNotice}</p>}
            <p className="helper warning-copy">Restore replaces the current local database. Only use a backup you trust. If the password is wrong or the file is damaged, the current data is left unchanged. Store the backup file separately from your PC.</p>
          </section>


          <section className="panel legacy-import-panel">
            <div className="panel-heading">
              <div><div className="eyebrow">MIGRATION</div><h2>{my ? "အရင် Voucher Data ထည့်သွင်းရန်" : "Import legacy voucher backup"}</h2></div>
              <span className="count-pill">JSON · 5 MB max</span>
            </div>
            <p className="helper">{my ? "MegaMagic Offline Voucher Desk အဟောင်းမှ JSON backup ကိုရွေးပြီး စာရင်းစစ်ဆေးပြီးမှ ထည့်သွင်းပါ။" : "Select a JSON backup exported by the original MegaMagic Offline Voucher Desk. The app validates it and checks duplicates before importing."}</p>
            <label className="secondary-button file-button">
              {my ? "JSON Backup ရွေးရန်" : "Choose legacy JSON backup"}
              <input type="file" accept="application/json,.json" disabled={legacyBusy} onChange={e => { const file = e.currentTarget.files?.[0]; void selectLegacyBackup(file); e.currentTarget.value = ""; }} />
            </label>
            {legacyPreview && <div className="legacy-preview">
              <div><span>Total batches</span><strong>{legacyPreview.batchCount}</strong></div>
              <div><span>Total voucher codes</span><strong>{legacyPreview.voucherCount.toLocaleString()}</strong></div>
              <div><span>New batches</span><strong>{legacyPreview.importableBatches}</strong></div>
              <div><span>Already imported</span><strong>{legacyPreview.alreadyImportedBatches}</strong></div>
            </div>}
            {legacyPreview && <button type="button" className="primary-button" disabled={legacyBusy || legacyPreview.importableBatches === 0} onClick={() => void importLegacyBackup()}>{legacyBusy ? "Importing…" : "Import validated batches"}</button>}
            {legacyNotice && <p className="notice" role="status">{legacyNotice}</p>}
            <p className="helper warning-copy">Six-digit codes are preserved exactly, including leading zeros. Duplicate codes in other batches stop the import. Legacy “used” vouchers become Disabled to prevent resale; this does not verify router state. Legacy cumulative uptime and combined data limits are preserved as import metadata, not converted into unsupported calendar-expiry or separate upload/download rules.</p>
          </section>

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

          {receipt && <div className={`receipt-overlay receipt-${receiptFormat}`} role="dialog" aria-modal="true" aria-label="Sale receipt">
            <div className="receipt-actions">
              <label>Paper size
                <select value={receiptFormat} onChange={e => setReceiptFormat(e.target.value as "a4" | "thermal")}>
                  <option value="a4">A4</option><option value="thermal">58 mm thermal</option>
                </select>
              </label>
              <button type="button" className="primary-button" onClick={() => window.print()}>Print receipt</button>
              <button type="button" className="text-button" onClick={() => setReceipt(null)}>Close</button>
            </div>
            <article className="receipt-paper">
              <h2>OFFLINE VOUCHER DESK</h2>
              <p>SALES RECEIPT</p>
              <div className="receipt-rule" />
              <div className="receipt-meta"><span>Receipt</span><span>{receipt.saleId.slice(0, 8).toUpperCase()}</span></div>
              <div className="receipt-meta"><span>Date</span><span>{new Date(receipt.soldAt).toLocaleString()}</span></div>
              <div className="receipt-meta"><span>Payment</span><span>{receipt.paymentMethod.toUpperCase()}</span></div>
              <div className="receipt-rule" />
              <strong>VOUCHERS</strong>
              {receipt.items.map(item => <div className="receipt-item" key={item.voucherCode}>
                <div><strong>{item.voucherCode}</strong><small>{item.planName || "Legacy plan"} · {item.batchName}</small></div>
                <span>{item.unitPrice.toLocaleString()} MMK</span>
              </div>)}
              <div className="receipt-rule" />
              <div className="receipt-meta"><strong>{receipt.voucherCount} voucher(s)</strong><strong>{receipt.totalAmount.toLocaleString()} MMK</strong></div>
              {receipt.note && <p>{receipt.note}</p>}
              <p className="receipt-thanks">Thank you!</p>
            </article>
          </div>}

          <footer>OFFLINE VOUCHER DESK <span>•</span> LOCAL-FIRST BY DESIGN</footer>
        </div>
      </section>
    </main>
  );
}

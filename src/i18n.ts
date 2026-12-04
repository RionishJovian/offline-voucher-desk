export type Language = "en" | "my";

const messages = {
  en: {
    eyebrow: "OFFLINE OPERATIONS",
    title: "Voucher Desk",
    subtitle: "Your hotspot business, ready even without internet.",
    dashboard: "Overview",
    inventory: "Voucher inventory",
    create: "Create voucher batch",
    batchName: "Batch name",
    quantity: "Quantity",
    generate: "Generate vouchers",
    recent: "Latest vouchers",
    empty: "No vouchers yet. Create your first batch.",
    local: "Local database",
    localStatus: "On this device",
    router: "Router connection",
    routerStatus: "Not configured",
    note: "Use the Router panel to export a script or push vouchers. Router features are not yet verified on real RouterOS hardware.",
    code: "Voucher code",
    batch: "Batch",
    created: "Created",
    count: "Vouchers created"
  },
  my: {
    eyebrow: "အင်တာနက်မလိုသော လုပ်ငန်းစနစ်",
    title: "Voucher Desk",
    subtitle: "အင်တာနက်မရှိလည်း HotSpot လုပ်ငန်းကို စီမံနိုင်ပါသည်။",
    dashboard: "ခြုံငုံသုံးသပ်ချက်",
    inventory: "Voucher စာရင်း",
    create: "Voucher အုပ်စုဖန်တီးရန်",
    batchName: "အုပ်စုအမည်",
    quantity: "အရေအတွက်",
    generate: "Voucher များဖန်တီးရန်",
    recent: "နောက်ဆုံး Voucher များ",
    empty: "Voucher မရှိသေးပါ။ ပထမဆုံးအုပ်စုကို ဖန်တီးပါ။",
    local: "စက်တွင်းဒေတာဘေ့စ်",
    localStatus: "ဤစက်တွင် သိမ်းဆည်းထားသည်",
    router: "Router ချိတ်ဆက်မှု",
    routerStatus: "မသတ်မှတ်ရသေးပါ",
    note: "Router panel ဖြင့် script ထုတ်ယူရန် သို့မဟုတ် Voucher များ ပို့ရန် ဖြစ်သည်။ Router အစစ်တွင် မစစ်ဆေးရသေးပါ။",
    code: "Voucher ကုဒ်",
    batch: "အုပ်စု",
    created: "ဖန်တီးချိန်",
    count: "ဖန်တီးပြီး Voucher အရေအတွက်"
  }
} as const;

export function t(language: Language) {
  return messages[language];
}

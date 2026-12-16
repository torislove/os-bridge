import React, { useState } from "react";
import { Check, Coffee, Copy, ExternalLink, Heart, Phone, QrCode, X } from "lucide-react";
import { DONATION_CONFIG } from "../config/donations";
import { openExternalUrl } from "../lib/tauri";

interface SupportModalProps {
  open: boolean;
  onClose: () => void;
}

export const SupportModal: React.FC<SupportModalProps> = ({ open, onClose }) => {
  const [copiedUpi, setCopiedUpi] = useState(false);
  const [copiedPhone, setCopiedPhone] = useState(false);

  if (!open) return null;

  const copyUpi = async () => {
    try {
      await navigator.clipboard.writeText(DONATION_CONFIG.upi.id);
      setCopiedUpi(true);
      setTimeout(() => setCopiedUpi(false), 2000);
    } catch {
      // Clipboard blocked
    }
  };

  const copyPhone = async () => {
    try {
      await navigator.clipboard.writeText(DONATION_CONFIG.developerPhone);
      setCopiedPhone(true);
      setTimeout(() => setCopiedPhone(false), 2000);
    } catch {
      // Clipboard blocked
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-md"
      role="dialog"
      aria-modal="true"
      aria-labelledby="support-modal-title"
    >
      <div className="animate-soft-reveal w-full max-w-lg rounded-3xl border border-white/[0.12] bg-[#101522]/95 p-6 shadow-2xl backdrop-blur-2xl">
        <div className="flex items-start justify-between gap-4">
          <div className="flex items-center gap-3">
            <div className="flex h-11 w-11 items-center justify-center rounded-2xl border border-rose-500/30 bg-rose-500/15 text-rose-400">
              <Heart className="h-5 w-5" />
            </div>
            <div>
              <h2 id="support-modal-title" className="text-base font-semibold text-white">
                {DONATION_CONFIG.projectName} • {DONATION_CONFIG.originBadge}
              </h2>
              <p className="text-xs text-slate-400">
                100% Free &amp; Open Source (MIT) • Created by{" "}
                <span className="font-semibold text-slate-200">
                  {DONATION_CONFIG.developerName}
                </span>
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close support dialog"
            className="rounded-full p-1.5 text-slate-400 transition hover:bg-white/10 hover:text-white"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Developer Contact Card */}
        <div className="mt-4 flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-white/[0.08] bg-white/[0.03] px-4 py-3">
          <div className="flex items-center gap-2.5 text-xs">
            <Phone className="h-4 w-4 text-sky-400" />
            <div>
              <div className="font-semibold text-white">
                {DONATION_CONFIG.developerName}
              </div>
              <div className="font-mono text-[11px] text-slate-300">
                Mobile: {DONATION_CONFIG.developerPhone}
              </div>
            </div>
          </div>

          <button
            type="button"
            onClick={copyPhone}
            className="inline-flex items-center gap-1 rounded-full border border-white/10 bg-white/5 px-3 py-1 text-[11px] text-slate-200 hover:bg-white/10"
          >
            {copiedPhone ? (
              <>
                <Check className="h-3 w-3 text-emerald-400" />
                Copied
              </>
            ) : (
              <>
                <Copy className="h-3 w-3" />
                Copy Number
              </>
            )}
          </button>
        </div>

        <p className="mt-4 text-xs leading-relaxed text-slate-300">
          Every feature is free forever with zero paywalls or ads. If OS-Bridge saves you time switching between Windows and Linux, you can support ongoing development below:
        </p>

        <div className="mt-4 grid gap-2 sm:grid-cols-2">
          <button
            type="button"
            onClick={() => openExternalUrl(DONATION_CONFIG.githubSponsorsUrl)}
            className="flex items-center justify-between rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-2.5 text-left text-xs font-medium text-white transition hover:border-sky-400/50 hover:bg-white/[0.08]"
          >
            <span>GitHub Sponsors</span>
            <ExternalLink className="h-3.5 w-3.5 text-slate-400" />
          </button>

          <button
            type="button"
            onClick={() => openExternalUrl(DONATION_CONFIG.buyMeACoffeeUrl)}
            className="flex items-center justify-between rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-2.5 text-left text-xs font-medium text-white transition hover:border-amber-400/50 hover:bg-white/[0.08]"
          >
            <span className="inline-flex items-center gap-2">
              <Coffee className="h-3.5 w-3.5 text-amber-400" />
              Buy Me a Coffee
            </span>
            <ExternalLink className="h-3.5 w-3.5 text-slate-400" />
          </button>

          <button
            type="button"
            onClick={() => openExternalUrl(DONATION_CONFIG.kofiUrl)}
            className="flex items-center justify-between rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-2.5 text-left text-xs font-medium text-white transition hover:border-sky-400/50 hover:bg-white/[0.08]"
          >
            <span>Ko-fi</span>
            <ExternalLink className="h-3.5 w-3.5 text-slate-400" />
          </button>

          <button
            type="button"
            onClick={() => openExternalUrl(DONATION_CONFIG.paypalUrl)}
            className="flex items-center justify-between rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-2.5 text-left text-xs font-medium text-white transition hover:border-sky-400/50 hover:bg-white/[0.08]"
          >
            <span>PayPal</span>
            <ExternalLink className="h-3.5 w-3.5 text-slate-400" />
          </button>
        </div>

        {/* UPI / Razorpay India */}
        <div className="mt-3.5 rounded-2xl border border-white/10 bg-white/[0.03] p-4">
          <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <div className="space-y-1.5">
              <div className="text-[11px] font-semibold uppercase tracking-wider text-sky-400">
                UPI / Razorpay (India)
              </div>
              <div className="flex items-center gap-2">
                <code className="rounded-lg border border-white/10 bg-black/40 px-2.5 py-1 text-xs text-slate-200">
                  {DONATION_CONFIG.upi.id}
                </code>
                <button
                  type="button"
                  onClick={copyUpi}
                  className="inline-flex items-center gap-1 rounded-lg border border-white/10 px-2.5 py-1 text-xs text-slate-300 hover:bg-white/10"
                >
                  {copiedUpi ? (
                    <>
                      <Check className="h-3 w-3 text-emerald-400" />
                      Copied
                    </>
                  ) : (
                    <>
                      <Copy className="h-3 w-3" />
                      Copy UPI
                    </>
                  )}
                </button>
              </div>
              <button
                type="button"
                onClick={() => openExternalUrl(DONATION_CONFIG.razorpayUrl)}
                className="inline-flex items-center gap-1.5 text-xs font-medium text-sky-400 hover:underline"
              >
                Open Razorpay.me
                <ExternalLink className="h-3 w-3" />
              </button>
            </div>

            <div className="flex h-16 w-16 shrink-0 flex-col items-center justify-center rounded-2xl border border-dashed border-white/15 bg-black/30 text-slate-500">
              {DONATION_CONFIG.upi.qrImageUrl ? (
                <img
                  src={DONATION_CONFIG.upi.qrImageUrl}
                  alt="UPI QR Code"
                  className="h-full w-full rounded-xl object-contain p-1"
                />
              ) : (
                <>
                  <QrCode className="h-6 w-6 text-slate-400" />
                  <span className="mt-0.5 text-[9px]">UPI QR</span>
                </>
              )}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};

import React, { useState, useEffect } from 'react';
import socket from '../socket';

export default function DebugModal({ isOpen, onClose, status, config, debugLogs = [], command }) {
  const [serverDebug, setServerDebug] = useState(null);
  const [copied, setCopied] = useState(false);

  const fetchDebug = async () => {
    try {
      const res = await fetch('/api/debug');
      if (res.ok) {
        const data = await res.json();
        setServerDebug(data);
      }
    } catch (_) {}
  };

  useEffect(() => {
    if (isOpen) {
      fetchDebug();
    }
  }, [isOpen, status?.mode, status?.lastError?.timestamp]);

  if (!isOpen) return null;

  const activeError = status?.lastError || serverDebug?.tshark?.status?.lastError;
  const activeCommand = command || serverDebug?.tshark?.command;
  const parserStats = serverDebug?.parser;

  const handleRetry = () => {
    socket.emit('retry_capture');
    setTimeout(fetchDebug, 500);
  };

  const handleClearLogs = () => {
    socket.emit('clear_debug_logs');
    setTimeout(fetchDebug, 200);
  };

  const handleCopyDiagnostics = async () => {
    const payload = {
      status,
      config,
      command: activeCommand,
      parser: parserStats,
      logs: debugLogs.slice(0, 30)
    };
    try {
      await navigator.clipboard.writeText(JSON.stringify(payload, null, 2));
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch (_) {}
  };

  const levelBadge = (level) => {
    if (level === 'error') return 'bg-rose-500/15 text-rose-500 border-rose-500/30';
    if (level === 'warn') return 'bg-amber-500/15 text-amber-500 border-amber-500/30';
    return 'bg-cyan-500/15 text-cyan-600 dark:text-cyan-400 border-cyan-500/30';
  };

  return (
    <div
      onClick={onClose}
      className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/40 backdrop-blur-sm animate-fade-in"
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="w-full max-w-2xl max-h-[85vh] p-6 rounded-3xl bg-neu-light-surface dark:bg-neu-dark-surface shadow-neu-lg dark:shadow-neu-dark-lg border border-white/60 dark:border-white/10 flex flex-col gap-4 overflow-hidden animate-scale-in"
      >
        {/* Header */}
        <div className="flex items-center justify-between border-b border-slate-300/40 dark:border-slate-800 pb-3 shrink-0">
          <div className="flex items-center gap-2.5">
            <span className="text-lg">🛠️</span>
            <div>
              <h3 className="text-base font-bold text-slate-800 dark:text-slate-100">
                Capture Diagnostics & Debug Console
              </h3>
              <p className="text-[11px] text-slate-400">
                Live tshark process telemetry, stderr output, and parser counters
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="w-8 h-8 rounded-full flex items-center justify-center bg-neu-light-surface dark:bg-neu-dark-surface shadow-neu-sm dark:shadow-neu-dark-sm text-slate-400 hover:text-slate-700 active-press"
          >
            ✕
          </button>
        </div>

        {/* Scrollable Body */}
        <div className="flex-1 overflow-y-auto space-y-4 pr-1">
          {/* Status Grid */}
          <div className="grid grid-cols-2 sm:grid-cols-4 gap-2.5 text-xs">
            <div className="p-3 rounded-2xl bg-black/5 dark:bg-white/5">
              <div className="text-[10px] uppercase font-bold text-slate-400">State</div>
              <div className={`font-mono font-bold mt-0.5 ${
                status?.mode === 'tshark'
                  ? 'text-emerald-500'
                  : status?.mode === 'error'
                  ? 'text-rose-500'
                  : 'text-amber-500'
              }`}>
                {status?.mode === 'tshark' ? 'LIVE' : status?.mode === 'error' ? 'ERROR' : 'PAUSED'}
              </div>
            </div>
            <div className="p-3 rounded-2xl bg-black/5 dark:bg-white/5">
              <div className="text-[10px] uppercase font-bold text-slate-400">Interface</div>
              <div className="font-mono font-bold text-slate-700 dark:text-slate-200 truncate mt-0.5">
                {status?.iface || config?.iface || '—'}
              </div>
            </div>
            <div className="p-3 rounded-2xl bg-black/5 dark:bg-white/5">
              <div className="text-[10px] uppercase font-bold text-slate-400">PID / Lines</div>
              <div className="font-mono font-bold text-slate-700 dark:text-slate-200 mt-0.5">
                {status?.pid || '—'} / {(status?.linesRead || 0).toLocaleString()}
              </div>
            </div>
            <div className="p-3 rounded-2xl bg-black/5 dark:bg-white/5">
              <div className="text-[10px] uppercase font-bold text-slate-400">Parsed / Err</div>
              <div className="font-mono font-bold text-slate-700 dark:text-slate-200 mt-0.5">
                {parserStats ? `${parserStats.parsedCount} / ${parserStats.errorCount}` : '—'}
              </div>
            </div>
          </div>

          {/* Active Error Card */}
          {activeError && (
            <div className="p-4 rounded-2xl bg-rose-500/10 border border-rose-500/30 flex flex-col gap-2">
              <div className="flex items-center justify-between gap-2">
                <span className="text-xs font-extrabold text-rose-500 uppercase tracking-wider">
                  Capture Error {activeError.code !== null && activeError.code !== undefined ? `(Code ${activeError.code})` : ''}
                </span>
                <button
                  onClick={handleRetry}
                  className="px-3 py-1 rounded-xl text-[11px] font-bold bg-rose-500 hover:bg-rose-600 text-white active-press"
                >
                  ↻ Retry Capture
                </button>
              </div>
              <div className="text-xs font-semibold text-slate-800 dark:text-slate-100">
                {activeError.message}
              </div>
              {activeError.hint && (
                <div className="text-xs text-slate-600 dark:text-slate-300 bg-black/5 dark:bg-black/20 p-2.5 rounded-xl">
                  <span className="font-bold text-amber-600 dark:text-amber-400">Fix hint: </span>
                  {activeError.hint}
                </div>
              )}
              {activeError.stderr && (
                <pre className="text-[11px] font-mono text-rose-600 dark:text-rose-300 bg-black/10 dark:bg-black/30 p-2.5 rounded-xl overflow-x-auto whitespace-pre-wrap break-all">
                  {activeError.stderr}
                </pre>
              )}
            </div>
          )}

          {/* Binary & Command */}
          <div className="p-3 rounded-2xl bg-black/5 dark:bg-white/5 space-y-1.5 text-xs">
            <div className="flex items-center justify-between">
              <span className="text-[10px] font-bold uppercase tracking-wider text-slate-400">
                tshark Binary
              </span>
              <span className="font-mono text-[11px] text-slate-700 dark:text-slate-300">
                {status?.binary || 'Not found'}
              </span>
            </div>
            {activeCommand && (
              <div>
                <div className="text-[10px] font-bold uppercase tracking-wider text-slate-400 mb-1">
                  Command Line
                </div>
                <div className="font-mono text-[10px] text-slate-600 dark:text-slate-300 bg-black/5 dark:bg-black/20 p-2 rounded-xl break-all">
                  {activeCommand}
                </div>
              </div>
            )}
          </div>

          {/* Live Debug Logs */}
          <div className="flex flex-col gap-2">
            <div className="flex items-center justify-between">
              <span className="text-xs font-bold uppercase tracking-wider text-slate-400">
                Capture Event Logs ({debugLogs.length})
              </span>
              <div className="flex items-center gap-2">
                <button
                  onClick={fetchDebug}
                  className="text-[11px] font-semibold text-slate-500 hover:text-neu-accent-orange active-press"
                >
                  Refresh
                </button>
                <button
                  onClick={handleClearLogs}
                  className="text-[11px] font-semibold text-slate-500 hover:text-rose-500 active-press"
                >
                  Clear
                </button>
              </div>
            </div>

            <div className="max-h-52 overflow-y-auto space-y-1.5 pr-1">
              {debugLogs.length === 0 ? (
                <div className="text-center py-6 text-xs text-slate-400">
                  No capture logs recorded yet.
                </div>
              ) : (
                debugLogs.map((entry) => (
                  <div
                    key={entry.id}
                    className="p-2.5 rounded-xl bg-black/5 dark:bg-white/5 text-xs flex flex-col gap-1"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-2 min-w-0">
                        <span className={`px-1.5 py-0.5 rounded text-[9px] font-bold uppercase border shrink-0 ${levelBadge(entry.level)}`}>
                          {entry.level}
                        </span>
                        <span className="font-medium text-slate-700 dark:text-slate-200 truncate">
                          {entry.message}
                        </span>
                      </div>
                      <span className="text-[10px] font-mono text-slate-400 shrink-0">
                        {new Date(entry.timestamp).toLocaleTimeString()}
                      </span>
                    </div>
                    {entry.details && (
                      <div className="font-mono text-[10px] text-slate-500 dark:text-slate-400 break-all pl-1">
                        {entry.details}
                      </div>
                    )}
                  </div>
                ))
              )}
            </div>
          </div>
        </div>

        {/* Footer Actions */}
        <div className="flex items-center justify-between gap-2 pt-2 border-t border-slate-300/40 dark:border-slate-800 shrink-0">
          <button
            onClick={handleCopyDiagnostics}
            className="px-3.5 py-2 rounded-xl text-xs font-bold bg-neu-light-surface dark:bg-neu-dark-surface shadow-neu-sm dark:shadow-neu-dark-sm text-slate-600 dark:text-slate-300 hover:text-neu-accent-orange active-press"
          >
            {copied ? '✔ Copied Diagnostics' : 'Copy Diagnostics JSON'}
          </button>
          <div className="flex items-center gap-2">
            <button
              onClick={handleRetry}
              className="px-3.5 py-2 rounded-xl text-xs font-bold bg-neu-light-surface dark:bg-neu-dark-surface shadow-neu-sm dark:shadow-neu-dark-sm text-slate-700 dark:text-slate-200 hover:text-emerald-500 active-press"
            >
              ↻ Restart Capture
            </button>
            <button
              onClick={onClose}
              className="px-4 py-2 rounded-xl text-xs font-bold bg-neu-accent-orange text-white shadow-md active-press"
            >
              Close
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

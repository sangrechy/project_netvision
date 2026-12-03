import React, { useState, useEffect, useRef } from 'react';
import socket from '../socket';

export default function Header({
  theme,
  setTheme,
  connected,
  status,
  config,
  interfaces,
  recording,
  onOpenRecordModal,
  onOpenDebugModal
}) {
  const [timeStr, setTimeStr] = useState('');
  const [showIfaceDropdown, setShowIfaceDropdown] = useState(false);
  const [showSubnetEditor, setShowSubnetEditor] = useState(false);
  const [subnetDraft, setSubnetDraft] = useState(config.subnet || '');

  const ifaceRef = useRef(null);
  const subnetRef = useRef(null);

  useEffect(() => {
    setSubnetDraft(config.subnet || '');
  }, [config.subnet]);

  useEffect(() => {
    const updateTime = () => {
      const now = new Date();
      setTimeStr(now.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' }));
    };
    updateTime();
    const interval = setInterval(updateTime, 1000);
    return () => clearInterval(interval);
  }, []);

  useEffect(() => {
    const handleClickOutside = (e) => {
      if (ifaceRef.current && !ifaceRef.current.contains(e.target)) {
        setShowIfaceDropdown(false);
      }
      if (subnetRef.current && !subnetRef.current.contains(e.target)) {
        setShowSubnetEditor(false);
      }
    };
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, []);

  const isCapturing = status?.running ?? false;
  const hasError = status?.mode === 'error' || !!status?.lastError;

  const handleToggleCapture = () => {
    socket.emit('toggle_capture', { start: !isCapturing });
  };

  const handleSelectIface = (ifaceName) => {
    socket.emit('change_interface', { iface: ifaceName });
    setShowIfaceDropdown(false);
  };

  const handleSaveSubnet = (e) => {
    e.preventDefault();
    const cleaned = subnetDraft.trim();
    if (cleaned) {
      socket.emit('change_subnet', { subnet: cleaned });
      setShowSubnetEditor(false);
    }
  };

  return (
    <header className="w-full flex flex-col lg:flex-row items-center justify-between gap-4 py-4 px-6 mb-2 rounded-3xl bg-neu-light-surface dark:bg-neu-dark-surface shadow-neu-flat dark:shadow-neu-dark-flat border border-white/60 dark:border-white/5 transition-all">
      {/* Brand & Status */}
      <div className="flex items-center gap-4">
        <div className="w-12 h-12 rounded-2xl flex items-center justify-center bg-neu-light-surface dark:bg-neu-dark-surface shadow-neu-sm dark:shadow-neu-dark-sm text-neu-accent-orange text-2xl font-bold">
          ⚡
        </div>
        <div>
          <div className="flex items-center gap-2">
            <h1 className="text-xl font-extrabold tracking-tight text-slate-800 dark:text-slate-100">
              NETVISION <span className="text-neu-accent-orange text-sm font-black px-2 py-0.5 rounded-full bg-neu-accent-orange/10 border border-neu-accent-orange/20">V2</span>
            </h1>
            <span
              className={`w-2.5 h-2.5 rounded-full ${
                !connected
                  ? 'bg-rose-500'
                  : isCapturing
                  ? 'bg-emerald-500 animate-ping'
                  : 'bg-amber-500'
              }`}
              title={!connected ? 'Backend disconnected' : isCapturing ? 'Capture active' : 'Capture paused'}
            />
          </div>
          <p className="text-xs font-medium text-slate-500 dark:text-slate-400">
            Passive Hotspot Traffic Intelligence • {config.platform === 'win32' ? 'Windows' : 'Linux'}
            {!connected && <span className="ml-2 text-rose-500 font-bold">• Reconnecting...</span>}
          </p>
        </div>
      </div>

      {/* Center Controls: Interface & Subnet */}
      <div className="flex flex-wrap items-center justify-center gap-3">
        {/* Interface Picker */}
        <div className="relative" ref={ifaceRef}>
          <button
            onClick={() => setShowIfaceDropdown(!showIfaceDropdown)}
            className="flex items-center gap-2 px-3.5 py-2 rounded-2xl text-xs font-semibold bg-neu-light-surface dark:bg-neu-dark-surface shadow-neu-sm dark:shadow-neu-dark-sm hover:text-neu-accent-orange active-press border border-white/40 dark:border-white/5"
            title="Select capture interface"
          >
            <span className="text-slate-400">IF:</span>
            <span className="font-mono text-slate-700 dark:text-slate-200">{config.iface || 'Auto'}</span>
            <span className="text-[10px] text-slate-400">▼</span>
          </button>

          {showIfaceDropdown && (
            <div className="absolute top-full left-0 mt-2 w-60 p-2 rounded-2xl bg-neu-light-surface dark:bg-neu-dark-surface shadow-neu-lg dark:shadow-neu-dark-lg border border-white/60 dark:border-white/10 z-50 animate-scale-in">
              <div className="text-[10px] font-bold uppercase tracking-wider text-slate-400 px-2 py-1 mb-1">
                Network Adapters
              </div>
              <div className="max-h-48 overflow-y-auto space-y-1">
                {interfaces.length === 0 ? (
                  <div className="px-2.5 py-2 text-xs text-slate-400">No active IPv4 adapters</div>
                ) : (
                  interfaces.map((iface) => (
                    <button
                      key={`${iface.name}-${iface.address}`}
                      onClick={() => handleSelectIface(iface.name)}
                      className={`w-full text-left px-2.5 py-1.5 rounded-xl text-xs flex flex-col transition-all ${
                        config.iface === iface.name
                          ? 'bg-neu-accent-orange text-white font-semibold'
                          : 'hover:bg-slate-200/50 dark:hover:bg-slate-700/50 text-slate-700 dark:text-slate-300'
                      }`}
                    >
                      <div className="flex items-center justify-between gap-2">
                        <span className="font-medium truncate">{iface.name}</span>
                        {iface.isHotspotCandidate && (
                          <span className="text-[9px] uppercase font-bold px-1.5 py-0.2 rounded bg-black/15">Hotspot</span>
                        )}
                      </div>
                      <span className="text-[10px] opacity-75 font-mono">{iface.address}</span>
                    </button>
                  ))
                )}
              </div>
            </div>
          )}
        </div>

        {/* Editable Subnet Pill */}
        <div className="relative" ref={subnetRef}>
          <button
            onClick={() => setShowSubnetEditor(!showSubnetEditor)}
            className="px-3.5 py-2 rounded-2xl text-xs font-mono bg-neu-light-surface dark:bg-neu-dark-surface shadow-neu-sm dark:shadow-neu-dark-sm border border-white/40 dark:border-white/5 text-slate-600 dark:text-slate-300 hover:text-neu-accent-orange active-press"
            title="Click to customize hotspot subnet prefix"
          >
            <span className="text-slate-400 font-sans text-[11px] mr-1">Subnet:</span>
            {config.subnet}*
          </button>

          {showSubnetEditor && (
            <form
              onSubmit={handleSaveSubnet}
              className="absolute top-full left-0 mt-2 w-60 p-3 rounded-2xl bg-neu-light-surface dark:bg-neu-dark-surface shadow-neu-lg dark:shadow-neu-dark-lg border border-white/60 dark:border-white/10 z-50 flex flex-col gap-2 animate-scale-in"
            >
              <label className="text-[10px] font-bold uppercase tracking-wider text-slate-400">
                Hotspot Subnet Prefix
              </label>
              <input
                type="text"
                value={subnetDraft}
                onChange={(e) => setSubnetDraft(e.target.value)}
                placeholder="e.g. 10.42.0. or 192.168.137."
                className="w-full px-2.5 py-1.5 rounded-xl text-xs font-mono bg-neu-light-surface dark:bg-neu-dark-surface shadow-neu-inset-sm dark:shadow-neu-dark-inset-sm border border-slate-300/40 dark:border-slate-800 text-slate-700 dark:text-slate-200 focus:outline-none"
                autoFocus
              />
              <div className="flex justify-end gap-1.5">
                <button
                  type="button"
                  onClick={() => setShowSubnetEditor(false)}
                  className="px-2.5 py-1 rounded-lg text-[11px] font-semibold text-slate-400 hover:text-slate-600"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  className="px-3 py-1 rounded-lg text-[11px] font-bold bg-neu-accent-orange text-white active-press"
                >
                  Apply
                </button>
              </div>
            </form>
          )}
        </div>

        {/* Capture Diagnostics / Debug Console Trigger */}
        <button
          onClick={onOpenDebugModal}
          className={`flex items-center gap-1.5 px-3 py-2 rounded-2xl text-xs font-bold active-press transition-all border ${
            hasError
              ? 'bg-rose-500/15 text-rose-600 dark:text-rose-400 border-rose-500/40 shadow-neu-inset-sm dark:shadow-neu-dark-inset-sm'
              : 'bg-neu-light-surface dark:bg-neu-dark-surface text-slate-600 dark:text-slate-300 shadow-neu-sm dark:shadow-neu-dark-sm border-white/40 dark:border-white/5 hover:text-neu-accent-orange'
          }`}
          title={status?.lastError?.message || 'Open capture diagnostics & debug logs'}
        >
          <span>{hasError ? '⚠️ Capture Error' : '🛠️ Debug'}</span>
        </button>

        {/* Recording Trigger */}
        <button
          onClick={onOpenRecordModal}
          className={`flex items-center gap-1.5 px-3 py-2 rounded-2xl text-xs font-bold active-press transition-all border ${
            recording?.recording
              ? 'bg-rose-500 text-white border-rose-600 shadow-neu-inset-sm animate-pulse'
              : 'bg-neu-light-surface dark:bg-neu-dark-surface text-slate-700 dark:text-slate-300 shadow-neu-sm dark:shadow-neu-dark-sm border-white/40 dark:border-white/5 hover:text-rose-500'
          }`}
        >
          <span className={`w-2 h-2 rounded-full ${recording?.recording ? 'bg-white' : 'bg-rose-500'}`} />
          <span>{recording?.recording ? `REC (${recording.count})` : 'Record'}</span>
        </button>
      </div>

      {/* Right Controls: Tactile Rocker Switch, Theme Toggle & Clock */}
      <div className="flex items-center gap-4">
        {/* Tactile Capture Rocker Switch */}
        <div className="flex items-center gap-2">
          <span className="text-[11px] font-bold text-slate-500 dark:text-slate-400 uppercase tracking-wider">
            {isCapturing ? 'Active' : 'Paused'}
          </span>
          <div
            onClick={handleToggleCapture}
            className="w-16 h-8 rounded-full p-1 cursor-pointer bg-neu-light-surface dark:bg-neu-dark-surface shadow-neu-inset dark:shadow-neu-dark-inset border border-slate-300/40 dark:border-slate-800 flex items-center transition-all select-none"
            title="Toggle Live Capture"
          >
            <div
              className={`w-6 h-6 rounded-full flex items-center justify-center text-[9px] font-black text-white shadow-neu-sm transition-transform duration-300 ${
                isCapturing
                  ? 'translate-x-8 bg-gradient-to-r from-neu-accent-orange to-red-500'
                  : 'translate-x-0 bg-slate-400 dark:bg-slate-600'
              }`}
            >
              {isCapturing ? 'ON' : 'OFF'}
            </div>
          </div>
        </div>

        {/* Theme Toggle Pill (Sun / Moon) */}
        <button
          onClick={() => setTheme(theme === 'dark' ? 'light' : 'dark')}
          className="w-10 h-10 rounded-2xl flex items-center justify-center bg-neu-light-surface dark:bg-neu-dark-surface shadow-neu-sm dark:shadow-neu-dark-sm active-press border border-white/50 dark:border-white/5 text-slate-700 dark:text-amber-400 hover:scale-105 transition-all"
          title={`Switch to ${theme === 'dark' ? 'Light' : 'Dark'} Mode`}
        >
          {theme === 'dark' ? '☀️' : '🌙'}
        </button>

        {/* Clock */}
        <div className="hidden sm:block text-xs font-mono font-bold text-slate-500 dark:text-slate-400 px-3 py-1.5 rounded-xl bg-neu-light-surface dark:bg-neu-dark-surface shadow-neu-inset-sm dark:shadow-neu-dark-inset-sm">
          {timeStr}
        </div>
      </div>
    </header>
  );
}

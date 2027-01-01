import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Soup from 'gi://Soup?version=3.0';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const API_BASE = 'http://127.0.0.1:48721';
const OPACITY_LEVELS = [0.88, 0.72, 0.56];

/**
 * GNOME Shell 46–51 version-safe vertical St.BoxLayout constructor.
 * `vertical` was deprecated in GNOME 48 and removed in GNOME 50/51 in favor of
 * `orientation: Clutter.Orientation.VERTICAL`.
 */
function createVerticalBoxLayout(params = {}) {
    const box = new St.BoxLayout(params);
    if ('orientation' in box) {
        box.orientation = Clutter.Orientation.VERTICAL;
    } else {
        box.vertical = true;
    }
    return box;
}

/**
 * ExileTome GNOME Wayland Overlay Bridge (100% read-only, zero game hooks, zero key injection).
 * Renders ExileTome's compact companion HUD inside `Main.uiGroup` and disables fullscreen
 * unredirect only while visible, guaranteeing the HUD floats above both Borderless Fullscreen
 * and Exclusive Fullscreen PoE 2 without stealing focus.
 */
export default class ExileTomeOverlayExtension extends Extension {
    enable() {
        this._enabled = true;
        this._closeGen = 0;
        this._closePending = false;
        this._session = new Soup.Session({timeout: 3});
        this._decoder = new TextDecoder('utf-8');
        this._visible = false;
        this._unredirectDisabled = false;
        this._pollSourceId = 0;
        this._inFlight = false;
        this._opacityIdx = 0;
        this._posX = 24;
        this._posY = 56;
        this._dragging = false;
        this._stageCaptureId = 0;
        this._dragStartX = 0;
        this._dragStartY = 0;
        this._winStartX = 24;
        this._winStartY = 56;
        this._lastRenderHash = '';
        this._activeDropId = null;

        this._buildHud();
        this._schedulePoll(1200);
    }

    disable() {
        this._enabled = false;
        this._closeGen += 1;
        this._closePending = false;
        this._stopDrag();
        if (this._pollSourceId) {
            GLib.Source.remove(this._pollSourceId);
            this._pollSourceId = 0;
        }
        this._setVisible(false);
        if (this._hud) {
            if (this._hud.get_parent()) {
                Main.layoutManager.removeChrome(this._hud);
            }
            this._hud.destroy();
            this._hud = null;
        }
        if (this._session) {
            this._session.abort();
            this._session = null;
        }
        this._decoder = null;
        this._activeDropId = null;
        this._lastRenderHash = '';
        this._head = null;
        this._titleLbl = null;
        this._lvlLbl = null;
        this._resBox = null;
        this._fireLbl = null;
        this._coldLbl = null;
        this._lightLbl = null;
        this._chaosLbl = null;
        this._opacityBtn = null;
        this._closeBtn = null;
        this._passiveBox = null;
        this._passiveTop = null;
        this._passiveKicker = null;
        this._passiveHop = null;
        this._passiveName = null;
        this._pendingLbl = null;
        this._verdictBox = null;
        this._verdictTop = null;
        this._sealLbl = null;
        this._cacheLbl = null;
        this._itemNameLbl = null;
        this._headlineLbl = null;
        this._deltasBox = null;
        this._actionsBox = null;
        this._equipBtn = null;
        this._holdBtn = null;
        this._dismissBtn = null;
        this._foot = null;
        this._hintLbl = null;
    }

    _clampToMonitor(rawX, rawY, pointerX, pointerY) {
        const margin = 8;
        const hudW = Math.max(1, Math.round(this._hud?.width ?? 0));
        const hudH = Math.max(1, Math.round(this._hud?.height ?? 0));
        const monitors = Main.layoutManager.monitors ?? [];
        const mon =
            monitors.find(
                m =>
                    pointerX >= m.x &&
                    pointerX < m.x + m.width &&
                    pointerY >= m.y &&
                    pointerY < m.y + m.height,
            ) ?? Main.layoutManager.primaryMonitor;
        if (!mon) {
            return [Math.max(margin, Math.round(rawX)), Math.max(margin, Math.round(rawY))];
        }
        const minX = mon.x + margin;
        const minY = mon.y + margin;
        const maxX = Math.max(minX, mon.x + mon.width - hudW - margin);
        const maxY = Math.max(minY, mon.y + mon.height - hudH - margin);
        return [
            Math.min(maxX, Math.max(minX, Math.round(rawX))),
            Math.min(maxY, Math.max(minY, Math.round(rawY))),
        ];
    }

    _startDrag(px, py) {
        this._stopDrag();
        if (!this._hud) return;
        this._dragging = true;
        this._dragStartX = px;
        this._dragStartY = py;
        this._winStartX = this._hud.x;
        this._winStartY = this._hud.y;
        this._stageCaptureId = global.stage.connect('captured-event', (_stage, event) => {
            if (!this._dragging || !this._hud) {
                this._stopDrag();
                return Clutter.EVENT_PROPAGATE;
            }
            const type = event.type();
            if (type === Clutter.EventType.MOTION) {
                const [cx, cy] = event.get_coords();
                const [clampedX, clampedY] = this._clampToMonitor(
                    this._winStartX + (cx - this._dragStartX),
                    this._winStartY + (cy - this._dragStartY),
                    cx,
                    cy,
                );
                this._posX = clampedX;
                this._posY = clampedY;
                this._hud.set_position(this._posX, this._posY);
                return Clutter.EVENT_STOP;
            }
            if (type === Clutter.EventType.BUTTON_RELEASE) {
                this._stopDrag();
                return Clutter.EVENT_STOP;
            }
            return Clutter.EVENT_PROPAGATE;
        });
    }

    _stopDrag() {
        this._dragging = false;
        if (this._stageCaptureId) {
            global.stage.disconnect(this._stageCaptureId);
            this._stageCaptureId = 0;
        }
    }

    _buildHud() {
        this._hud = createVerticalBoxLayout({
            style_class: 'et-hud-root',
            reactive: true,
            can_focus: false,
            x: this._posX,
            y: this._posY,
        });

        // Draggable header bar
        this._head = new St.BoxLayout({
            style_class: 'et-hud-head',
            reactive: true,
            x_expand: true,
        });
        this._head.connect('button-press-event', (_actor, event) => {
            if (event.get_button() !== 1) return Clutter.EVENT_PROPAGATE;
            const [px, py] = event.get_coords();
            this._startDrag(px, py);
            return Clutter.EVENT_STOP;
        });

        this._titleLbl = new St.Label({text: 'ExileTome', style_class: 'et-hud-title'});
        this._lvlLbl = new St.Label({text: '', style_class: 'et-hud-lvl'});
        this._resBox = new St.BoxLayout({x_expand: true, x_align: Clutter.ActorAlign.END, style: 'spacing: 6px;'});
        this._fireLbl = new St.Label({text: '', style_class: 'et-hud-res-fire'});
        this._coldLbl = new St.Label({text: '', style_class: 'et-hud-res-cold'});
        this._lightLbl = new St.Label({text: '', style_class: 'et-hud-res-light'});
        this._chaosLbl = new St.Label({text: '', style_class: 'et-hud-res-chaos'});
        this._resBox.add_child(this._fireLbl);
        this._resBox.add_child(this._coldLbl);
        this._resBox.add_child(this._lightLbl);
        this._resBox.add_child(this._chaosLbl);

        this._opacityBtn = new St.Button({label: '◐', style_class: 'et-hud-icon-btn'});
        this._opacityBtn.connect('clicked', () => {
            this._opacityIdx = (this._opacityIdx + 1) % OPACITY_LEVELS.length;
            this._applyOpacity();
        });
        this._closeBtn = new St.Button({label: '×', style_class: 'et-hud-icon-btn'});
        this._closeBtn.connect('clicked', () => {
            if (!this._enabled) return;
            const closeGen = ++this._closeGen;
            this._closePending = true;
            this._setVisible(false);
            this._postJson('/api/overlay/toggle', {open: false})
                .catch(() => {})
                .finally(() => {
                    if (this._closeGen === closeGen) {
                        this._closePending = false;
                    }
                });
        });

        this._head.add_child(this._titleLbl);
        this._head.add_child(this._lvlLbl);
        this._head.add_child(this._resBox);
        this._head.add_child(this._opacityBtn);
        this._head.add_child(this._closeBtn);
        this._hud.add_child(this._head);

        // Next Passive strip
        this._passiveBox = createVerticalBoxLayout({style_class: 'et-hud-section'});
        this._passiveTop = new St.BoxLayout({x_expand: true});
        this._passiveKicker = new St.Label({text: 'PRÓXIMA PASSIVA', style_class: 'et-hud-kicker', x_expand: true});
        this._passiveHop = new St.Label({text: '', style_class: 'et-hud-hop'});
        this._passiveTop.add_child(this._passiveKicker);
        this._passiveTop.add_child(this._passiveHop);
        this._passiveName = new St.Label({text: '—', style_class: 'et-hud-passive-name'});
        this._passiveBox.add_child(this._passiveTop);
        this._passiveBox.add_child(this._passiveName);
        this._hud.add_child(this._passiveBox);

        // Pending parallel triage indicator
        this._pendingLbl = new St.Label({text: '', style_class: 'et-hud-pending', visible: false});
        this._hud.add_child(this._pendingLbl);

        // Verdict card
        this._verdictBox = createVerticalBoxLayout({style_class: 'et-hud-section', visible: false});
        this._verdictTop = new St.BoxLayout({x_expand: true, style: 'spacing: 6px;'});
        this._sealLbl = new St.Label({text: '', style_class: 'et-hud-seal'});
        this._cacheLbl = new St.Label({text: '', style_class: 'et-hud-hop', visible: false});
        this._verdictTop.add_child(this._sealLbl);
        this._verdictTop.add_child(this._cacheLbl);

        this._itemNameLbl = new St.Label({text: '', style_class: 'et-hud-item-name'});
        this._headlineLbl = new St.Label({text: '', style_class: 'et-hud-headline'});
        this._headlineLbl.clutter_text.line_wrap = true;
        this._deltasBox = new St.BoxLayout({style_class: 'et-hud-deltas'});
        this._actionsBox = new St.BoxLayout({style_class: 'et-hud-actions'});

        this._equipBtn = new St.Button({label: '✓ Equipar', style_class: 'et-hud-btn-equip'});
        this._holdBtn = new St.Button({label: 'Baú', style_class: 'et-hud-btn-hold'});
        this._dismissBtn = new St.Button({label: 'Ignorar', style_class: 'et-hud-btn-dismiss'});

        this._equipBtn.connect('clicked', () => {
            if (!this._enabled || !this._activeDropId) return;
            const id = this._activeDropId;
            this._postJson(`/api/ledger/triage/${encodeURIComponent(id)}/equip`, {})
                .then(() => {
                    if (this._enabled) this._pollOnce();
                })
                .catch(() => {});
        });
        this._holdBtn.connect('clicked', () => {
            if (!this._enabled || !this._activeDropId) return;
            const id = this._activeDropId;
            this._postJson(`/api/ledger/triage/${encodeURIComponent(id)}/hold`, {})
                .then(() => {
                    if (this._enabled) this._pollOnce();
                })
                .catch(() => {});
        });
        this._dismissBtn.connect('clicked', () => {
            if (!this._enabled || !this._activeDropId) return;
            const id = this._activeDropId;
            this._deleteReq(`/api/ledger/triage/${encodeURIComponent(id)}`)
                .then(() => {
                    if (this._enabled) this._pollOnce();
                })
                .catch(() => {});
        });

        this._actionsBox.add_child(this._equipBtn);
        this._actionsBox.add_child(this._holdBtn);
        this._actionsBox.add_child(this._dismissBtn);

        this._verdictBox.add_child(this._verdictTop);
        this._verdictBox.add_child(this._itemNameLbl);
        this._verdictBox.add_child(this._headlineLbl);
        this._verdictBox.add_child(this._deltasBox);
        this._verdictBox.add_child(this._actionsBox);
        this._hud.add_child(this._verdictBox);

        // Footer
        this._foot = new St.BoxLayout({style_class: 'et-hud-foot', x_expand: true});
        this._hintLbl = new St.Label({text: '● Ctrl+C ativo (Triagem)', style_class: 'et-hud-hint', x_expand: true});
        this._foot.add_child(this._hintLbl);
        this._hud.add_child(this._foot);

        this._hud.hide();
        Main.layoutManager.addTopChrome(this._hud, {
            affectsInputRegion: true,
            trackFullscreen: false,
        });
        this._applyOpacity();
    }

    _applyOpacity() {
        if (!this._hud) return;
        const alpha = OPACITY_LEVELS[this._opacityIdx] ?? 0.84;
        this._hud.set_style(`background-color: rgba(12, 11, 9, ${alpha});`);
    }

    _setUnredirectDisabled(disabled) {
        if (disabled === this._unredirectDisabled) return;
        try {
            if (global.compositor && typeof global.compositor.disable_unredirect === 'function') {
                if (disabled) global.compositor.disable_unredirect();
                else global.compositor.enable_unredirect();
                this._unredirectDisabled = disabled;
            } else if (typeof Meta.disable_unredirect_for_display === 'function') {
                if (disabled) Meta.disable_unredirect_for_display(global.display);
                else Meta.enable_unredirect_for_display(global.display);
                this._unredirectDisabled = disabled;
            }
        } catch (_e) {
            // Non-fatal on compositors without unredirect control
        }
    }

    _setVisible(visible) {
        if (!this._hud || visible === this._visible) return;
        this._visible = visible;
        if (visible) {
            this._setUnredirectDisabled(true);
            this._hud.show();
            Main.uiGroup.set_child_above_sibling(this._hud, null);
        } else {
            this._stopDrag();
            this._hud.hide();
            this._setUnredirectDisabled(false);
        }
    }

    _schedulePoll(ms) {
        if (this._pollSourceId) {
            GLib.Source.remove(this._pollSourceId);
            this._pollSourceId = 0;
        }
        this._pollSourceId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
            if (!this._enabled) {
                this._pollSourceId = 0;
                return GLib.SOURCE_REMOVE;
            }
            this._pollOnce();
            return GLib.SOURCE_CONTINUE;
        });
    }

    _getJson(path) {
        return new Promise((resolve, reject) => {
            if (!this._enabled || !this._session) return reject(new Error('closed'));
            const msg = Soup.Message.new('GET', `${API_BASE}${path}`);
            this._session.send_and_read_async(msg, GLib.PRIORITY_DEFAULT, null, (sess, res) => {
                try {
                    const bytes = sess.send_and_read_finish(res);
                    if (!this._enabled || !this._decoder) {
                        return reject(new Error('closed'));
                    }
                    if (msg.status_code < 200 || msg.status_code >= 300) {
                        return reject(new Error(`HTTP ${msg.status_code}`));
                    }
                    const text = this._decoder.decode(bytes.get_data());
                    resolve(JSON.parse(text));
                } catch (err) {
                    reject(err);
                }
            });
        });
    }

    _postJson(path, payload) {
        return new Promise((resolve, reject) => {
            if (!this._enabled || !this._session) return reject(new Error('closed'));
            const msg = Soup.Message.new('POST', `${API_BASE}${path}`);
            const body = JSON.stringify(payload ?? {});
            msg.set_request_body_from_bytes('application/json', new GLib.Bytes(body));
            this._session.send_and_read_async(msg, GLib.PRIORITY_DEFAULT, null, (sess, res) => {
                try {
                    sess.send_and_read_finish(res);
                    resolve(true);
                } catch (err) {
                    reject(err);
                }
            });
        });
    }

    _deleteReq(path) {
        return new Promise((resolve, reject) => {
            if (!this._enabled || !this._session) return reject(new Error('closed'));
            const msg = Soup.Message.new('DELETE', `${API_BASE}${path}`);
            this._session.send_and_read_async(msg, GLib.PRIORITY_DEFAULT, null, (sess, res) => {
                try {
                    sess.send_and_read_finish(res);
                    resolve(true);
                } catch (err) {
                    reject(err);
                }
            });
        });
    }

    async _pollOnce() {
        if (!this._enabled || !this._hud || !this._session || this._inFlight || this._closePending) {
            return;
        }
        const pollGen = this._closeGen;
        this._inFlight = true;
        try {
            const status = await this._getJson('/api/status');
            if (!this._enabled || !this._hud || !this._session) return;
            const shouldShow = Boolean(status?.overlay_open);
            if (shouldShow && (pollGen !== this._closeGen || this._closePending)) {
                return;
            }
            this._setVisible(shouldShow);
            if (!shouldShow) {
                return;
            }
            const [snap, ledger] = await Promise.all([
                this._getJson('/api/snapshot'),
                this._getJson('/api/ledger'),
            ]);
            if (!this._enabled || !this._hud || !this._session) return;
            if (pollGen !== this._closeGen || this._closePending) return;
            this._renderState(status, snap, ledger);
        } catch (_err) {
            // ExileTome Desktop is not running — hide quietly
            if (this._enabled && this._hud) {
                this._setVisible(false);
            }
        } finally {
            this._inFlight = false;
        }
    }

    _computeRes(snap) {
        let fire = 0, cold = 0, light = 0, chaos = 0;
        const items = Object.entries(snap?.equipped_items ?? {})
            .filter(([k]) => !['LifeFlask', 'ManaFlask', 'Charm', 'Charm2', 'Charm3', 'Weapon2', 'Offhand2'].includes(k))
            .map(([, v]) => v);
        for (const j of Object.values(snap?.socketed_jewels ?? {})) items.push(j);
        for (const it of items) {
            const lines = [...(it.implicits ?? []), ...(it.explicits ?? []), ...(it.runes_and_enchants ?? [])];
            for (const line of lines) {
                const low = String(line).toLowerCase();
                if (!(low.includes('resistance') || low.includes('resistência'))) continue;
                if (low.includes('penetrat') || low.includes('penetra') || low.includes('maximum ') || low.includes('máxima')) continue;
                const m = low.match(/([+-]?\d+)(?:\([^)]*\))?%/);
                if (!m) continue;
                const val = parseInt(m[1], 10);
                if (low.includes('all elemental') || low.includes('todas as resistências elementais')) {
                    fire += val; cold += val; light += val;
                } else {
                    if (low.includes('fire') || low.includes('fogo')) fire += val;
                    if (low.includes('cold') || low.includes('frio') || low.includes('gelo')) cold += val;
                    if (low.includes('lightning') || low.includes('elétric') || low.includes('raio')) light += val;
                    if (low.includes('chaos') || low.includes('caos')) chaos += val;
                }
            }
        }
        return {fire, cold, light, chaos};
    }

    _renderState(status, snap, ledger) {
        if (!this._enabled || !this._hud) return;
        const res = this._computeRes(snap);
        const charName = snap?.character?.character_name || 'ExileTome';
        const lvl = snap?.character?.level != null ? `${snap.character.level}` : '';
        const enNames = status?.english_game_names !== false;
        const nextPassive =
            (ledger?.passive_roadmap ?? []).find(p => !p.completed && p.kind !== 'ascendancy') ??
            (ledger?.passive_roadmap ?? []).find(p => !p.completed) ??
            null;
        const pending = status?.pending_triage ?? [];
        const drop = (ledger?.triage_items ?? [])[0] ?? null;
        const topAlert = (ledger?.smart_stash?.alerts ?? [])[0] ?? null;

        const nextStep0 = nextPassive?.path_steps?.[0] ?? null;
        const hash = JSON.stringify({
            charName, lvl, res, enNames,
            np: nextPassive?.id, nh: nextPassive?.hop_cost, ns0: nextStep0,
            pend: pending.map(p => p.id),
            dropId: drop?.id, dropCache: drop?.from_cache,
            alertId: topAlert?.id, alertTitle: topAlert?.title,
            mode: status?.capture_mode,
        });
        if (hash === this._lastRenderHash) return;
        this._lastRenderHash = hash;

        this._titleLbl.set_text(charName);
        this._lvlLbl.set_text(lvl ? `Nv.${lvl}` : '');
        this._fireLbl.set_text(`F:${res.fire}%`);
        this._coldLbl.set_text(`G:${res.cold}%`);
        this._lightLbl.set_text(`R:${res.light}%`);
        this._chaosLbl.set_text(`C:${res.chaos}%`);

        if (nextPassive) {
            const pBase = enNames
                ? (nextPassive.name_en || nextPassive.name_pt)
                : (nextPassive.name_pt || nextPassive.name_en);
            const steps = nextPassive.path_steps ?? [];
            this._passiveName.set_text(steps.length > 1 ? `${steps[0]} → ${pBase}` : pBase);
            const hopLabel = nextPassive.hop_cost != null
                ? `${nextPassive.hop_cost} pts`
                : (nextPassive.kind === 'ascendancy' ? 'ASC' : '');
            this._passiveHop.set_text(hopLabel);
            this._passiveHop.visible = Boolean(hopLabel);
        } else {
            this._passiveName.set_text('Abra Passivas para gerar rota');
            this._passiveHop.visible = false;
        }

        if (pending.length > 0) {
            const first = pending[0].name;
            this._pendingLbl.set_text(
                pending.length === 1
                    ? `Analisando: ${first}...`
                    : `Analisando ${pending.length} itens (${first})...`
            );
            this._pendingLbl.visible = true;
        } else if (topAlert) {
            this._pendingLbl.set_text(`Baú: ${topAlert.title}`);
            this._pendingLbl.visible = true;
        } else {
            this._pendingLbl.visible = false;
        }

        if (drop) {
            this._activeDropId = drop.id;
            const v = String(drop.verdict || 'KEEP').toUpperCase();
            const isGem = drop.item?.category === 'gem';
            const equippable = (drop.item?.slot && drop.item.slot !== 'Unknown') || isGem;
            const sealWord =
                v === 'UPGRADE'
                    ? (isGem ? 'USAR' : (equippable ? 'EQUIPAR' : 'BAÚ'))
                    : v === 'CRAFT'
                        ? 'CRAFT · BAÚ'
                        : v === 'KEEP'
                            ? 'BAÚ'
                            : 'NÃO VALE';
            const rec =
                v === 'UPGRADE'
                    ? (equippable ? 'equip' : 'stash')
                    : v === 'SELL'
                        ? 'skip'
                        : 'stash';

            this._verdictBox.style_class = `et-hud-section et-hud-verdict-${v.toLowerCase()}`;
            this._sealLbl.style_class = `et-hud-seal et-hud-seal-${v.toLowerCase()}`;
            this._sealLbl.set_text(`${sealWord} · ${drop.score}`);
            this._cacheLbl.set_text('CACHE');
            this._cacheLbl.visible = Boolean(drop.from_cache);
            this._itemNameLbl.set_text(drop.item?.name || 'Item');
            this._headlineLbl.set_text(drop.headline || '');

            this._deltasBox.destroy_all_children();
            for (const c of (drop.comparison ?? []).slice(0, 3)) {
                const txt = String(c);
                const cls = txt.trim().startsWith('+')
                    ? 'et-hud-delta et-hud-delta-pos'
                    : txt.trim().startsWith('-')
                        ? 'et-hud-delta et-hud-delta-neg'
                        : 'et-hud-delta';
                this._deltasBox.add_child(new St.Label({text: txt, style_class: cls}));
            }
            this._equipBtn.visible = Boolean(equippable);
            this._equipBtn.set_label(isGem ? '✓ Usar' : '✓ Equipar');
            this._equipBtn.style_class = rec === 'equip' ? 'et-hud-btn-equip' : 'et-hud-btn-dismiss';
            this._holdBtn.style_class = rec === 'stash' ? 'et-hud-btn-hold' : 'et-hud-btn-dismiss';
            this._dismissBtn.style_class = rec === 'skip' ? 'et-hud-btn-skip' : 'et-hud-btn-dismiss';
            this._verdictBox.visible = true;
        } else {
            this._activeDropId = null;
            this._verdictBox.visible = false;
        }

        const mode = status?.capture_mode;
        this._hintLbl.set_text(
            mode === 'equip'
                ? '● Modo Atualizar Equipamentos (Ctrl+C)'
                : mode === 'stash'
                    ? '● Modo Capturar pro Baú (Ctrl+C)'
                    : '● Ctrl+C ativo (Triagem rápida)'
        );
    }
}

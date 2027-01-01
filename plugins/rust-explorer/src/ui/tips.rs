#![allow(unsafe_op_in_unsafe_fn)]
use super::*;

// ---------- toolbar tooltips ----------

pub(crate) const TIP_TIMER: usize = 5;
pub(crate) const TIP_DELAY: u32 = 450; // how long the pointer rests on a button before its tooltip shows
pub(crate) const TIP_GAP: i32 = 6;

/// Tooltip text of a toolbar element ("" = none), so every button says what it does.
pub(crate) fn tip_text(k: i32) -> &'static str {
    match k {
        BACK => t!("Назад", "Back", ja: "戻る", pt: "Voltar", zh: "后退", es: "Atrás", de: "Zurück", fr: "Précédent", tr: "Geri", tw: "上一頁", uk: "Назад", id: "Kembali"),
        FWD => t!("Вперёд", "Forward", ja: "進む", pt: "Avançar", zh: "前进", es: "Adelante", de: "Vorwärts", fr: "Suivant", tr: "İleri", tw: "下一頁", uk: "Уперед", id: "Maju"),
        UP => t!("Вверх", "Up", ja: "上へ", pt: "Acima", zh: "向上一级", es: "Subir", de: "Nach oben", fr: "Monter", tr: "Yukarı", tw: "上一層", uk: "Угору", id: "Naik"),
        RELOAD => t!("Обновить", "Refresh", ja: "最新の情報に更新", pt: "Atualizar", zh: "刷新", es: "Actualizar", de: "Aktualisieren", fr: "Actualiser", tr: "Yenile", tw: "重新整理", uk: "Оновити", id: "Segarkan"),
        NEW => new_label(),
        SEARCH => t!("Поиск", "Search", ja: "検索", pt: "Pesquisar", zh: "搜索", es: "Buscar", de: "Suchen", fr: "Rechercher", tr: "Ara", tw: "搜尋", uk: "Пошук", id: "Cari"),
        VIEW => viewmode::title(),
        MORE => t!("Меню папки", "Folder menu", ja: "フォルダー メニュー", pt: "Menu da pasta", zh: "文件夹菜单", es: "Menú de carpeta", de: "Ordner-Menü", fr: "Menu du dossier", tr: "Klasör menüsü", tw: "資料夾功能表", uk: "Меню теки", id: "Menu folder"),
        SCOPE => t!("Область поиска (нажмите для смены)", "Search scope (click to switch)", ja: "検索範囲（クリックして切替）", pt: "Escopo da pesquisa (clique para alternar)", zh: "搜索范围（点击切换）", es: "Ámbito de búsqueda (clic para cambiar)", de: "Suchbereich (Klick zum Wechseln)", fr: "Portée de recherche (cliquer pour changer)", tr: "Arama kapsamı (değiştirmek için tıkla)", tw: "搜尋範圍（按一下即可切換）", ko: "검색 범위 (클릭하여 전환)", uk: "Область пошуку (натисніть для зміни)", id: "Cakupan pencarian (klik untuk mengganti)"),
        SIDE => t!("Панель сведений", "Details pane", ja: "詳細ウィンドウ", pt: "Painel de detalhes", zh: "详细信息窗格", es: "Panel de detalles", de: "Detailbereich", fr: "Volet Détails", tr: "Ayrıntılar bölmesi", tw: "詳細資料窗格", ko: "세부 정보 창", uk: "Панель відомостей", id: "Panel detail"),
        ALL => t!("Все вкладки", "All tabs", ja: "すべてのタブ", pt: "Todas as guias", zh: "所有标签页", es: "Todas las pestañas", de: "Alle Tabs", fr: "Tous les onglets", tr: "Tüm sekmeler", tw: "所有分頁", ko: "모든 탭", uk: "Усі вкладки", id: "Semua tab"),
        PLUS => t!("Новая вкладка", "New tab", ja: "新しいタブ", pt: "Nova guia", zh: "新建标签页", es: "Nueva pestaña", de: "Neuer Tab", fr: "Nouvel onglet", tr: "Yeni sekme", tw: "新增分頁", uk: "Нова вкладка", id: "Tab baru"),
        k if (CMD..CMD_END).contains(&k) => [
            t!("Вырезать", "Cut", ja: "切り取り", pt: "Recortar", zh: "剪切", es: "Cortar", de: "Ausschneiden", fr: "Couper", tw: "剪下", uk: "Вирізати", id: "Potong"),
            t!("Копировать", "Copy", ja: "コピー", pt: "Copiar", zh: "复制", es: "Copiar", de: "Kopieren", fr: "Copier", tr: "Kopyala", tw: "複製", uk: "Копіювати", id: "Salin"),
            t!("Вставить", "Paste", ja: "貼り付け", pt: "Colar", zh: "粘贴", es: "Pegar", de: "Einfügen", fr: "Coller", tr: "Yapıştır", tw: "貼上", uk: "Вставити", id: "Tempel"),
            t!("Переименовать", "Rename", ja: "名前の変更", pt: "Renomear", zh: "重命名", es: "Cambiar nombre", de: "Umbenennen", fr: "Renommer", tr: "Yeniden adlandır", tw: "重新命名", ko: "이름 바꾸기", uk: "Перейменувати", id: "Ganti nama"),
            t!("Удалить", "Delete", ja: "削除", pt: "Excluir", zh: "删除", es: "Eliminar", de: "Löschen", fr: "Supprimer", tr: "Sil", tw: "刪除", uk: "Видалити", id: "Hapus"),
            ps_label(),
            ps_admin_label(),
        ][(k - CMD) as usize],
        _ => "",
    }
}

/// The same with the tabs: one too narrow for its name says which folder it is.
pub(crate) fn tip_of(l: &Layout, k: i32) -> std::borrow::Cow<'static, str> {
    let Some(i) = k.checked_sub(TAB).and_then(|i| usize::try_from(i).ok()).filter(|_| k < CLOSE) else { return tip_text(k).into() };
    let narrow = l.tabs.get(i).is_some_and(|t| !winy_common::caption::has_cross(t.right - t.left, sc(96), false));
    let dir = ST.with(|c| c.try_borrow().ok().and_then(|s| s.tabs.get(i).map(|t| t.dir.clone()))).filter(|_| narrow);
    dir.map_or("".into(), |d| if this_pc(&d) { label(&d) } else { d.display().to_string() }.into())
}

/// The box of toolbar element `k` in the chrome's client coordinates.
pub(crate) fn key_rect(l: &Layout, k: i32) -> Option<RECT> {
    match k {
        BACK => Some(l.back), FWD => Some(l.fwd), UP => Some(l.up), RELOAD => Some(l.reload), NEW => Some(l.new),
        SEARCH => Some(l.search), VIEW => Some(l.view), SIDE => Some(l.side), MORE => Some(l.more), PLUS => Some(l.plus), ALL => Some(l.all),
        SCOPE => { let r = SCOPE_RECT.get(); (r.right > r.left).then_some(r) }
        k if (CMD..CMD_END).contains(&k) => l.cmds.get((k - CMD) as usize).copied(),
        k if (TAB..CLOSE).contains(&k) => l.tabs.get((k - TAB) as usize).copied(),
        _ => None,
    }
}

/// Top-left of a `w` x `h` tooltip centered under the screen rect `anchor`, inside `area` (the monitor's work area).
/// Below the button; above it when there is no room below.
pub(crate) fn tip_pos(anchor: RECT, (tw, th): (i32, i32), area: RECT, gap: i32) -> (i32, i32) {
    let x = (anchor.left + (anchor.right - anchor.left - tw) / 2).min(area.right - tw).max(area.left);
    let y = if anchor.bottom + gap + th <= area.bottom { anchor.bottom + gap } else { (anchor.top - gap - th).max(area.top) };
    (x, y)
}

unsafe extern "system" fn tip_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m != WM_PAINT { return DefWindowProcW(h, m, wp, lp); }
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let dc = BeginPaint(h, &mut ps);
    let mut r: RECT = std::mem::zeroed();
    GetClientRect(h, &mut r);
    fill(dc, r, pal().line, sc(8));
    fill(dc, rc(1, 1, r.right - 1, r.bottom - 1), pal().bg, sc(7));
    let f = font(12, 400, ui_face()) as HFONT;
    let of = SelectObject(dc, f);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, pal().text); // the tip follows the current style, so its label stays readable in dark and light themes
    let mut tr = rc(sc(10), sc(5), r.right - sc(9), r.bottom - sc(5));
    TIPTEXT.with_borrow(|s| { DrawTextW(dc, w(s).as_ptr(), -1, &mut tr, DT_LEFT | DT_NOPREFIX | DT_WORDBREAK); });
    SelectObject(dc, of);
    DeleteObject(f);
    EndPaint(h, &ps);
    0
}

pub(crate) unsafe fn hide_tip(hwnd: HWND) {
    KillTimer(hwnd, TIP_TIMER);
    let tw = TIPWND.get() as HWND;
    if !tw.is_null() && IsWindowVisible(tw) != 0 { ShowWindow(tw, SW_HIDE); }
}

/// Shows the tooltip of toolbar element `k` right under its button.
pub(crate) unsafe fn show_tip(hwnd: HWND, k: i32) {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut cr);
    let l = layout(cr.right, ST.with(|c| c.try_borrow().map_or(1, |s| s.tabs.len())));
    let text = tip_of(&l, k);
    if text.is_empty() { return; }
    let Some(r) = key_rect(&l, k) else { return };
    let mut tw = TIPWND.get() as HWND;
    if tw.is_null() {
        let inst = GetModuleHandleW(ptr::null());
        let class = w("RxTip");
        let wc = WNDCLASSW { lpfnWndProc: Some(tip_proc), hInstance: inst, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc);
        tw = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, class.as_ptr(), ptr::null(), WS_POPUP, 0, 0, 1, 1, GetAncestor(hwnd, GA_ROOT), ptr::null_mut(), inst, ptr::null());
        TIPWND.set(tw as isize);
    }
    if tw.is_null() { return; }
    // measure the text at 12 px, the same font the painter uses
    let dc = GetDC(tw);
    let f = font(12, 400, ui_face()) as HFONT;
    let of = SelectObject(dc, f);
    let mut tr = rc(0, 0, 0, 0);
    DrawTextW(dc, w(&text).as_ptr(), -1, &mut tr, DT_CALCRECT | DT_NOPREFIX | DT_SINGLELINE);
    SelectObject(dc, of);
    DeleteObject(f);
    ReleaseDC(tw, dc);
    let (t_w, t_h) = (tr.right + sc(20), tr.bottom + sc(10));
    let mut at = POINT { x: r.left, y: r.top };
    ClientToScreen(hwnd, &mut at);
    let bw = r.right - r.left;
    let anchor = rc(at.x, at.y, at.x + bw, at.y + (r.bottom - r.top));
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    let area = if GetMonitorInfoW(MonitorFromPoint(POINT { x: at.x + bw / 2, y: at.y }, MONITOR_DEFAULTTONEAREST), &mut mi) != 0 {
        mi.rcWork
    } else {
        rc(0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
    };
    let (x, y) = tip_pos(anchor, (t_w, t_h), area, sc(TIP_GAP));
    TIPTEXT.replace(text.into_owned());
    SetWindowRgn(tw, CreateRoundRectRgn(0, 0, t_w + 1, t_h + 1, sc(8), sc(8)), 1);
    SetWindowPos(tw, HWND_TOPMOST, x, y, t_w, t_h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    InvalidateRect(tw, ptr::null(), 1);
}

/// Floating hint that follows the pointer while a dragged tab is outside the tab bar.
pub(crate) unsafe fn show_drag_hint(hwnd: HWND, x: i32, y: i32, text: &str) {
    let mut tw = TIPWND.get() as HWND;
    if tw.is_null() {
        let inst = GetModuleHandleW(ptr::null());
        let class = w("RxTip");
        let wc = WNDCLASSW { lpfnWndProc: Some(tip_proc), hInstance: inst, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc);
        tw = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, class.as_ptr(), ptr::null(), WS_POPUP, 0, 0, 1, 1, GetAncestor(hwnd, GA_ROOT), ptr::null_mut(), inst, ptr::null());
        TIPWND.set(tw as isize);
    }
    if tw.is_null() { return; }
    let fresh = TIPTEXT.with_borrow(|s| s.as_str() != text);
    if fresh {
        let dc = GetDC(tw);
        let f = font(12, 400, ui_face()) as HFONT;
        let of = SelectObject(dc, f);
        let mut tr = rc(0, 0, 0, 0);
        DrawTextW(dc, w(text).as_ptr(), -1, &mut tr, DT_CALCRECT | DT_NOPREFIX | DT_SINGLELINE);
        SelectObject(dc, of);
        DeleteObject(f);
        ReleaseDC(tw, dc);
        let (t_w, t_h) = (tr.right + sc(20), tr.bottom + sc(10));
        TIPSIZE.set((t_w, t_h));
        TIPTEXT.replace(text.to_owned());
        SetWindowRgn(tw, CreateRoundRectRgn(0, 0, t_w + 1, t_h + 1, sc(8), sc(8)), 1);
        InvalidateRect(tw, ptr::null(), 1);
    }
    let (t_w, t_h) = TIPSIZE.get();
    let mut pt = POINT { x, y };
    ClientToScreen(hwnd, &mut pt);
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    let area = if GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut mi) != 0 {
        mi.rcWork
    } else {
        rc(0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
    };
    let px = (pt.x + sc(16)).clamp(area.left, (area.right - t_w).max(area.left));
    let py = if pt.y + sc(18) + t_h <= area.bottom { pt.y + sc(18) } else { (pt.y - t_h - sc(12)).max(area.top) };
    SetWindowPos(tw, HWND_TOPMOST, px, py, t_w, t_h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
}

/// Hides the toolbar tooltip now (the window went inactive while the pointer still rested on a button).
pub unsafe fn dismiss_tip() {
    let tab = ST.with(|c| c.try_borrow().map_or(ptr::null_mut(), |s| s.tab));
    if !tab.is_null() { hide_tip(tab); }
}

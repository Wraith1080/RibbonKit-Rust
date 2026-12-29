//! Small host-owned catalogs for the Foundations page. Direction is independent.
use ribbonkit_core::Target;
use ribbonkit_gpui::RibbonResources;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Language {
    English,
    Indonesian,
    Arabic,
    Hebrew,
    Mixed,
}

impl Language {
    pub fn next(self) -> Self {
        match self {
            Self::English => Self::Indonesian,
            Self::Indonesian => Self::Arabic,
            Self::Arabic => Self::Hebrew,
            Self::Hebrew => Self::Mixed,
            Self::Mixed => Self::English,
        }
    }

    pub fn button(self) -> &'static str {
        match self {
            Self::English => "Language · EN",
            Self::Indonesian => "Language · ID",
            Self::Arabic => "Language · AR",
            Self::Hebrew => "Language · HE",
            Self::Mixed => "Mixed scripts",
        }
    }

    pub fn ribbon_name(self) -> &'static str {
        match self {
            Self::English => "Document commands",
            Self::Indonesian => "Perintah dokumen",
            Self::Arabic => "أوامر المستند",
            Self::Hebrew => "פקודות מסמך",
            Self::Mixed => "Document commands · 文書",
        }
    }

    pub fn resources(self) -> RibbonResources {
        use ribbonkit_gpui::ScrollAction::*;
        let strings = match self {
            Self::English => RibbonResources::new("en-US")
                .tab_list_name("Ribbon tabs")
                .split_arrow_name("split.guides", "Guide options"),
            Self::Indonesian => RibbonResources::new("id-ID")
                .minimize_names("Minimalkan pita", "Pulihkan pita")
                .scroll_name(StripStart, "Gulir tab mundur")
                .scroll_name(StripEnd, "Gulir tab maju")
                .scroll_name(BodyStart, "Gulir pita mundur")
                .scroll_name(BodyEnd, "Gulir pita maju")
                .scroll_name(FlyoutStart, "Gulir grup mundur")
                .scroll_name(FlyoutEnd, "Gulir grup maju")
                .tab_list_name("Tab pita")
                .text("tab.home", "Beranda")
                .text("tab.view", "Tampilan")
                .text("tab.insert", "Sisipkan")
                .text("tab.layout", "Tata letak")
                .text("tab.references", "Referensi")
                .text("tab.review", "Tinjau")
                .text("tab.tools", "Alat dokumen")
                .text("tab.format", "Pemformatan")
                .text("tab.help", "Bantuan")
                .text("edit.advanced", "Cari lanjutan")
                .text("group.font", "Fon")
                .text("group.favorites", "Favorit")
                .text("group.clipboard", "Papan klip")
                .text("group.editing", "Pengeditan")
                .text("group.view", "Tampilan")
                .text("commands.bold", "Tebal")
                .text("edit.paint", "Salin format")
                .text("edit.cut", "Potong")
                .text("edit.copy", "Salin")
                .text("edit.paste", "Tempel")
                .text("edit.find", "Cari")
                .text("edit.replace", "Ganti")
                .text("edit.select", "Pilih semua")
                .text("tab.controls", "Kontrol")
                .text("group.selection", "Pilihan")
                .text("group.splits", "Tombol terpisah")
                .text("group.options", "Opsi")
                .text("mixed", "Pilihan campuran")
                .text("spacing", "Spasi baris")
                .text("spacing.single", "Tunggal")
                .text("spacing.medium", "1,5 baris")
                .text("spacing.double", "Ganda")
                .text("view.guides", "Tampilkan panduan")
                .text("view.grid", "Garis kisi")
                .text("paste.heading", "Opsi tempel")
                .text("paste.special", "Spesial")
                .text("paste.picture", "Sebagai gambar")
                .text("paste.format", "Format")
                .text("paste.original", "Dari sumber")
                .text("paste.match", "Ikuti tujuan")
                .text(
                    "paste.source.help",
                    "Pertahankan fon, warna dan spasi paragraf asli.",
                )
                .text(
                    "paste.palette.help",
                    "Gunakan warna biru, hijau kebiruan dan emas dari dokumen ini.",
                )
                .text(
                    "edit.paste_source",
                    "Pertahankan pemformatan sumber dan gaya paragraf asli",
                )
                .text("edit.paste_theme", "Gunakan warna dokumen")
                .text("edit.paste_link", "Tempel tautan")
                .text("edit.paste_png", "Gambar bitmap")
                .text("edit.paste_svg", "Gambar vektor")
                .text("edit.paste_text", "Tempel teks saja")
                .text("view.guide_options", "Pengaturan panduan")
                .text("view.grid_options", "Pengaturan kisi")
                .split_arrow_name("split.paste", "Opsi tempel")
                .split_arrow_name("split.guides", "Opsi panduan")
                .split_arrow_name("split.grid", "Opsi garis kisi")
                .text("select", "Pilih")
                .text("sections", "Pilih bagian")
                .text("select.heading", "Alat pemilihan")
                .text("sections.heading", "Bagian dokumen")
                .text("edit.objects", "Pilih objek")
                .text("edit.similar", "Pilih teks serupa")
                .text("font.launcher", "Opsi fon lainnya")
                .text("clipboard.launcher", "Opsi papan klip")
                .text("view.launcher", "Opsi tampilan"),
            Self::Arabic => RibbonResources::new("ar-SA")
                .minimize_names("تصغير الشريط", "استعادة الشريط")
                .scroll_name(StripStart, "تمرير علامات التبويب للخلف")
                .scroll_name(StripEnd, "تمرير علامات التبويب للأمام")
                .scroll_name(BodyStart, "تمرير الشريط للخلف")
                .scroll_name(BodyEnd, "تمرير الشريط للأمام")
                .scroll_name(FlyoutStart, "تمرير المجموعة للخلف")
                .scroll_name(FlyoutEnd, "تمرير المجموعة للأمام")
                .tab_list_name("علامات تبويب الشريط")
                .text("tab.home", "الصفحة الرئيسية")
                .text("tab.view", "عرض")
                .text("tab.insert", "إدراج")
                .text("tab.layout", "تخطيط الصفحة")
                .text("tab.references", "مراجع")
                .text("tab.review", "مراجعة")
                .text("tab.tools", "أدوات المستند")
                .text("tab.format", "تنسيق")
                .text("tab.help", "تعليمات")
                .text("edit.advanced", "بحث متقدم")
                .text("group.font", "خط")
                .text("group.favorites", "المفضلة")
                .text("group.clipboard", "الحافظة")
                .text("group.editing", "تحرير")
                .text("group.view", "عرض")
                .text("commands.bold", "غامق")
                .text("edit.paint", "نسخ التنسيق")
                .text("edit.cut", "قص")
                .text("edit.copy", "نسخ")
                .text("edit.paste", "لصق")
                .text("edit.find", "بحث")
                .text("edit.replace", "استبدال")
                .text("edit.select", "تحديد الكل")
                .text("font.launcher", "خيارات الخط")
                .text("clipboard.launcher", "خيارات الحافظة")
                .text("view.launcher", "خيارات العرض"),
            Self::Hebrew => RibbonResources::new("he-IL")
                .minimize_names("מזער את רצועת הכלים", "שחזר את רצועת הכלים")
                .scroll_name(StripStart, "גלילת כרטיסיות אחורה")
                .scroll_name(StripEnd, "גלילת כרטיסיות קדימה")
                .scroll_name(BodyStart, "גלילת רצועת הכלים אחורה")
                .scroll_name(BodyEnd, "גלילת רצועת הכלים קדימה")
                .scroll_name(FlyoutStart, "גלילת הקבוצה אחורה")
                .scroll_name(FlyoutEnd, "גלילת הקבוצה קדימה")
                .tab_list_name("כרטיסיות רצועת הכלים")
                .text("tab.home", "בית")
                .text("tab.view", "תצוגה")
                .text("tab.insert", "הוספה")
                .text("tab.layout", "פריסת עמוד")
                .text("tab.references", "הפניות")
                .text("tab.review", "סקירה")
                .text("tab.tools", "כלי מסמך")
                .text("tab.format", "עיצוב")
                .text("tab.help", "עזרה")
                .text("edit.advanced", "חיפוש מתקדם")
                .text("group.font", "גופן")
                .text("group.favorites", "מועדפים")
                .text("group.clipboard", "לוח")
                .text("group.editing", "עריכה")
                .text("group.view", "תצוגה")
                .text("commands.bold", "מודגש")
                .text("edit.paint", "מברשת עיצוב")
                .text("edit.cut", "גזור")
                .text("edit.copy", "העתק")
                .text("edit.paste", "הדבק")
                .text("edit.find", "חפש")
                .text("edit.replace", "החלף")
                .text("edit.select", "בחר הכל")
                .text("font.launcher", "אפשרויות גופן")
                .text("clipboard.launcher", "אפשרויות לוח")
                .text("view.launcher", "אפשרויות תצוגה"),
            Self::Mixed => RibbonResources::new("en-US")
                .tab_list_name("Ribbon tabs")
                .text("tab.home", "Home · الرئيسية (12)")
                .text("tab.view", "View · תצוגה 42")
                .text("commands.bold", "太字")
                .text("group.font", "Cafe\u{301}")
                .text("group.favorites", "Favorites ⭐")
                .text("edit.paint", "FormatPainterWithAVeryLongUnbrokenLabel")
                .text("edit.copy", "نسخ (Ctrl+C)")
                .text("edit.paste", "貼り付け")
                .text("edit.find", "חיפוש (Ctrl+F)")
                .text("edit.select", "选择全部")
                .accessible_name(
                    Target::Placement("font.launcher".into()),
                    "More font options · 字体",
                ),
        };
        let strings = if matches!(self, Self::Indonesian) {
            (1..=40).fold(strings, |s, n| {
                s.text(format!("section.{n}"), format!("Bagian {n}"))
            })
        } else {
            strings
        };
        use ribbonkit_themes::Rgb;
        strings
            .menu_slot(
                "document.colors",
                ribbonkit_gpui::MenuFace::Swatches(vec![
                    Rgb(40, 94, 180),
                    Rgb(0, 146, 138),
                    Rgb(230, 166, 50),
                ]),
            )
            .icon("bold.svg", "editor/bold.svg")
            .icon("compact-bold.svg", "editor/bold.svg")
            .icon("paste.svg", "editor/paste.svg")
            .icon("grid.svg", "editor/grid.svg")
            .icon("guides.svg", "editor/guides.svg")
            .icon("copy.svg", "editor/copy.svg")
            .icon("cut.svg", "editor/cut.svg")
            .icon("brush.svg", "editor/brush.svg")
    }
}

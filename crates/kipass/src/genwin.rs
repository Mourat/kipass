//! The password generator window (KeePass `PwGeneratorForm`).

use crate::strings;
use gtk4::{self as gtk, prelude::*};
use kdbx::generator::{generate, Options};
use std::rc::Rc;

/// `on_ok` receives the password when the user confirms; without it the window only offers "copy".
pub fn show(parent: &gtk::Window, on_ok: Option<Box<dyn Fn(String)>>) {
    let win = gtk::Window::builder().transient_for(parent).modal(true).title(strings::plain("PwGeneratorForm.#title", "Генератор паролей")).resizable(false).build();
    let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
    for f in [gtk::Widget::set_margin_top, gtk::Widget::set_margin_bottom, gtk::Widget::set_margin_start, gtk::Widget::set_margin_end] {
        f(root.upcast_ref(), 14);
    }

    let d = Options::default();
    let check = |key: &str, fallback: &str, on: bool| {
        let c = gtk::CheckButton::with_mnemonic(&strings::mnemonic(&format!("PwGeneratorForm.{key}"), fallback));
        c.set_active(on);
        c
    };
    let len = gtk::SpinButton::with_range(1.0, 1024.0, 1.0);
    len.set_value(d.length as f64);
    let upper = check("m_cbUpperCase", "_Заглавные буквы", d.upper);
    let lower = check("m_cbLowerCase", "_Строчные буквы", d.lower);
    let digits = check("m_cbDigits", "_Цифры", d.digits);
    let minus = check("m_cbMinus", "_Минус", d.minus);
    let underline = check("m_cbUnderline", "Подч_ёркивание", d.underline);
    let space = check("m_cbSpace", "Пробе_л", d.space);
    let special = check("m_cbSpecial", "Особ_ые символы", d.special);
    let brackets = check("m_cbBrackets", "Ско_бки", d.brackets);
    let lookalike = check("m_cbExcludeLookAlike", "_Исключать похожие символы", d.exclude_lookalike);
    let unique = check("m_cbNoRepeat", "_Запретить повтор символов", d.unique);
    let custom = gtk::Entry::builder().hexpand(true).build();
    let exclude = gtk::Entry::builder().hexpand(true).build();

    let grid = gtk::Grid::builder().row_spacing(4).column_spacing(12).build();
    let lbl = |key: &str, fallback: &str| {
        let l = gtk::Label::with_mnemonic(&strings::mnemonic(&format!("PwGeneratorForm.{key}"), fallback));
        l.set_xalign(0.0);
        l
    };
    grid.attach(&lbl("m_lblNumGenChars", "Символов в создаваемом пароле:"), 0, 0, 1, 1);
    grid.attach(&len, 1, 0, 1, 1);
    let sets = [&upper, &lower, &digits, &minus, &underline, &space, &special, &brackets, &lookalike, &unique];
    for (i, c) in sets.iter().enumerate() {
        grid.attach(*c, 0, i as i32 + 1, 2, 1);
    }
    grid.attach(&lbl("m_lblCustomChars", "Также включать символы:"), 0, 11, 1, 1);
    grid.attach(&custom, 1, 11, 1, 1);
    grid.attach(&lbl("m_lblExcludeChars", "Исключать символы:"), 0, 12, 1, 1);
    grid.attach(&exclude, 1, 12, 1, 1);

    let notebook = gtk::Notebook::new();
    notebook.append_page(&grid, Some(&gtk::Label::new(Some(&strings::plain("PwGeneratorForm.m_tabSettings", "Настройки")))));
    let preview = gtk::TextView::builder().editable(false).monospace(true).build();
    let preview_scroll = gtk::ScrolledWindow::builder().child(&preview).min_content_height(200).min_content_width(380).build();
    notebook.append_page(&preview_scroll, Some(&gtk::Label::new(Some(&strings::plain("PwGeneratorForm.m_tabPreview", "Предпросмотр паролей")))));
    root.append(&notebook);

    // The result line: the password, its strength and a copy button.
    let result = gtk::Entry::builder().hexpand(true).build();
    result.add_css_class("monospace");
    let again = gtk::Button::with_label("Создать");
    let copy = gtk::Button::with_label("Копировать");
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    line.append(&result);
    line.append(&again);
    line.append(&copy);
    root.append(&line);
    let bits = gtk::Label::builder().xalign(0.0).build();
    root.append(&bits);

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    let ok = gtk::Button::with_label(&strings::plain("PwGeneratorForm.m_btnOK", "OK"));
    ok.add_css_class("suggested-action");
    let cancel = gtk::Button::with_label(&strings::plain("PwGeneratorForm.m_btnCancel", "Отмена"));
    buttons.append(&ok);
    buttons.append(&cancel);
    root.append(&buttons);
    win.set_child(Some(&root));
    win.set_default_widget(Some(&ok));

    let read = {
        let (len, upper, lower, digits, minus, underline, space, special, brackets, lookalike, unique, custom, exclude) =
            (len.clone(), upper.clone(), lower.clone(), digits.clone(), minus.clone(), underline.clone(), space.clone(), special.clone(), brackets.clone(), lookalike.clone(), unique.clone(), custom.clone(), exclude.clone());
        move || Options {
            length: len.value() as usize,
            upper: upper.is_active(),
            lower: lower.is_active(),
            digits: digits.is_active(),
            minus: minus.is_active(),
            underline: underline.is_active(),
            space: space.is_active(),
            special: special.is_active(),
            brackets: brackets.is_active(),
            custom: custom.text().to_string(),
            exclude: exclude.text().to_string(),
            exclude_lookalike: lookalike.is_active(),
            unique: unique.is_active(),
        }
    };
    let regen: Rc<dyn Fn()> = {
        let (result, bits, preview) = (result.clone(), bits.clone(), preview.clone());
        Rc::new(move || {
            let o = read();
            match generate(&o) {
                Ok(p) => {
                    result.set_text(&p);
                    bits.set_text(&format!("Качество: {:.0} бит", o.bits()));
                    let mut text = String::new();
                    for _ in 0..12 {
                        text += &generate(&o).unwrap_or_default();
                        text.push('\n');
                    }
                    preview.buffer().set_text(&text);
                }
                Err(e) => {
                    result.set_text("");
                    bits.set_text(&match e {
                        "no characters selected" => "Не выбрано ни одного символа.".to_string(),
                        _ => "Недостаточно разных символов для такой длины.".to_string(),
                    });
                    preview.buffer().set_text("");
                }
            }
        })
    };
    for c in sets {
        let r = regen.clone();
        c.connect_toggled(move |_| r());
    }
    for e in [&custom, &exclude] {
        let r = regen.clone();
        e.connect_changed(move |_| r());
    }
    {
        let r = regen.clone();
        len.connect_value_changed(move |_| r());
    }
    {
        let r = regen.clone();
        again.connect_clicked(move |_| r());
    }
    {
        let result = result.clone();
        let win = win.clone();
        copy.connect_clicked(move |_| win.clipboard().set_text(&result.text()));
    }
    {
        let win = win.clone();
        cancel.connect_clicked(move |_| win.close());
    }
    {
        let win = win.clone();
        let result = result.clone();
        ok.connect_clicked(move |_| {
            // A password the user has edited by hand is kept as typed.
            let p = result.text().to_string();
            if let Some(f) = &on_ok {
                if !p.is_empty() {
                    f(p);
                }
            }
            win.close();
        });
    }
    regen();
    win.present();
}

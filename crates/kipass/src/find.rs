//! The Find window (KeePass `SearchForm`).

use crate::strings::tr;
use crate::strings;
use gtk4::{self as gtk, prelude::*};
use kdbx::search::Query;

pub fn show(parent: &gtk::Window, initial: &Query, done: impl Fn(Query) + 'static) {
    let win = gtk::Window::builder().transient_for(parent).modal(true).title(strings::plain("MainForm.m_menuMain.m_menuFindInDatabase", "Find").trim_end_matches('.')).resizable(false).build();
    let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
    for f in [gtk::Widget::set_margin_top, gtk::Widget::set_margin_bottom, gtk::Widget::set_margin_start, gtk::Widget::set_margin_end] {
        f(root.upcast_ref(), 14);
    }
    let label = gtk::Label::with_mnemonic(&strings::mnemonic("SearchForm.m_lblSearchFor", "Find _what:"));
    label.set_xalign(0.0);
    let text = gtk::Entry::builder().text(&initial.text).width_chars(48).activates_default(true).build();
    label.set_mnemonic_widget(Some(&text));
    root.append(&label);
    root.append(&text);

    let boxed = |title: &str| {
        let f = gtk::Frame::new(Some(title));
        let b = gtk::Box::new(gtk::Orientation::Vertical, 2);
        for set in [gtk::Widget::set_margin_top, gtk::Widget::set_margin_bottom, gtk::Widget::set_margin_start, gtk::Widget::set_margin_end] {
            set(b.upcast_ref(), 6);
        }
        f.set_child(Some(&b));
        (f, b)
    };
    let check = |key: &str, fallback: &str, on: bool| {
        let c = gtk::CheckButton::with_mnemonic(&strings::mnemonic(key, fallback));
        c.set_active(on);
        c
    };
    let (where_frame, where_box) = boxed(&strings::plain("SearchForm.m_grpSearchIn", "Search in"));
    let title = check("SearchForm.m_cbTitle", tr("_Title"), initial.title);
    let user = check("SearchForm.m_cbUserName", tr("_User name"), initial.user);
    let password = check("SearchForm.m_cbPassword", tr("P_assword"), initial.password);
    let url = check("SearchForm.m_cbUrl", "UR_L", initial.url);
    let notes = check("SearchForm.m_cbNotes", tr("_Notes"), initial.notes);
    let other = check("SearchForm.m_cbStringsOther", tr("_Other strings"), initial.other);
    let tags = check("SearchForm.m_cbTags", tr("Ta_gs"), initial.tags);
    let group = check("SearchForm.m_cbGroupName", tr("Group _name"), initial.group_name);
    for c in [&title, &user, &password, &url, &notes, &other, &tags, &group] {
        where_box.append(c);
    }
    root.append(&where_frame);

    let (opt_frame, opt_box) = boxed(&strings::plain("SearchForm.m_grpOptions", "Options"));
    let case = check("SearchForm.m_cbMatchCase", tr("_Case sensitive"), initial.case_sensitive);
    let regex = check("SearchForm.m_rbModeRegular", tr("_Regular expression"), initial.regex);
    let expired = check("SearchForm.m_cbExcludeExpired", tr("E_xclude expired entries"), initial.exclude_expired);
    for c in [&case, &regex, &expired] {
        opt_box.append(c);
    }
    root.append(&opt_frame);

    let err = gtk::Label::builder().xalign(0.0).build();
    err.add_css_class("error");
    root.append(&err);

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    let ok = gtk::Button::with_mnemonic(&strings::mnemonic("SearchForm.m_btnOK", "_Find"));
    ok.add_css_class("suggested-action");
    let cancel = gtk::Button::with_label(&strings::plain("SearchForm.m_btnCancel", "Cancel"));
    buttons.append(&ok);
    buttons.append(&cancel);
    root.append(&buttons);
    win.set_child(Some(&root));
    win.set_default_widget(Some(&ok));

    {
        let win = win.clone();
        cancel.connect_clicked(move |_| win.close());
    }
    {
        let win = win.clone();
        ok.connect_clicked(move |_| {
            let q = Query {
                text: text.text().to_string(),
                title: title.is_active(),
                user: user.is_active(),
                password: password.is_active(),
                url: url.is_active(),
                notes: notes.is_active(),
                other: other.is_active(),
                tags: tags.is_active(),
                group_name: group.is_active(),
                case_sensitive: case.is_active(),
                regex: regex.is_active(),
                exclude_expired: expired.is_active(),
            };
            if let Err(e) = kdbx::search::Matcher::new(&q) {
                err.set_text(&tr("Invalid regular expression: {e}").replace("{e}", &e.to_string()));
                return;
            }
            done(q);
            win.close();
        });
    }
    win.present();
}

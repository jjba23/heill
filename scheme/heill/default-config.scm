;; heill -- a welcome screen for Wayland desktops, in Rust, GTK4 and GNU Guile Scheme
;;
;; SPDX-License-Identifier: MIT
;; Copyright © Josep Bigorra <jjbigorra@gmail.com>

;;; Commentary:
;;
;; A complete settings file, printed by `heill --dump-default-config'.
;;
;; Copy it to $XDG_CONFIG_HOME/heill/settings.scm and change what you like; a
;; session that renders its own settings file writes the same shape, so a hand
;; edit and a render are the same input to heill.
;;
;; Every key is optional.  One you leave out keeps the built-in screen's value,
;; which is why this file can be six lines long and still be a whole welcome
;; screen.

;;; Code:

(use-modules (heill config))

(heill!
 #:title "Heill!"
 #:greeting "Welcome. This desktop is yours to shape."
 #:subtitle "Heill is Old Norse for hail, and for being whole."

 ;; The material.  A skin with no #:foreground takes whichever ink reads
 ;; against its own background, so a generated palette can name one colour.
 #:skin (skin #:background "#161a24"
              #:accent "#7aa2f7"
              ;; The wash between the desktop and the card.
              #:veil "rgba(0, 0, 0, 0.45)"
              #:radius 20
              #:opacity 0.95)

 #:sections
 (list
  ;; A row runs a command or opens an address, and its hint is the chord that
  ;; does the same thing from the keyboard - so the screen teaches the binding
  ;; it is a shortcut for.  #:keywords is what the filter finds a row by when
  ;; the label does not say the word: this one answers "apps" and "search".
  (section
   #:title "Start here"
   #:description "The three keys this desktop is built around."
   #:rows
   (list (row #:label "The launcher"
              #:hint "Super+Space"
              #:icon "system-search-symbolic"
              #:description "Applications, windows, files, the clipboard and the session menu."
              #:keywords '("apps" "search" "windows" "clipboard")
              #:command "hittir --launcher")
         (row #:label "A terminal"
              #:hint "Super+Return"
              #:icon "utilities-terminal-symbolic"
              #:keywords '("shell" "kitty" "console")
              #:command "kitty")
         (row #:label "The manual"
              #:icon "help-browser-symbolic"
              #:description "Every page, and where to start."
              #:keywords '("docs" "documentation" "read")
              ;; A one-time row: the manual is offered on the first login and
              ;; not on the hundredth.  `heill --reset-used' brings it back.
              #:once #t
              #:url "https://www.gnu.org/software/guile/manual/")))

  (section
   #:title "Make it yours"
   #:description "Nothing here is a mock-up: each row does what it says."
   #:rows
   (list (row #:label "Edit this screen"
              #:icon "document-edit-symbolic"
              #:description "It is a Scheme file at $XDG_CONFIG_HOME/heill/settings.scm."
              #:keywords '("settings" "scheme" "config" "edit")
              #:command
              "sh -c '${EDITOR:-xdg-open} \"${XDG_CONFIG_HOME:-$HOME/.config}/heill/settings.scm\"'")
         (row #:label "The desktop's own documentation"
              #:icon "x-office-document-symbolic"
              ;; A badge is a small pill beside the label: it marks a row a
              ;; machine has just started offering, and nothing else.
              #:badge "new"
              #:keywords '("docs" "project")
              #:url "https://github.com/jjba23/heks-linux"))))

 ;; The footer.  #:dismiss #f draws no checkbox at all, for a screen that is
 ;; shown on purpose rather than at login.
 #:dismiss "Never show this again"
 #:close "Let's go"

 ;; The card's largest size; it grows with its rows up to this.
 #:width 780
 #:height 760

 ;; Close the card this many seconds after it appears, unless a hand stops it.
 ;; Zero is off, and the shipped default is off: a countdown is for a screen a
 ;; session shows at login, not for one a person opened.
 #:timeout 0

 ;; A settings file that never wants this screen says #f here.  The checkbox
 ;; answers the same question for one machine at a time, and leaves this file
 ;; alone.
 #:show-at-login #t)

;;; default-config.scm ends here

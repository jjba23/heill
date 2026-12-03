;; heill -- a welcome screen for Wayland desktops, in Rust, GTK4 and GNU Guile Scheme
;;
;; SPDX-License-Identifier: MIT
;; Copyright © Josep Bigorra <jjbigorra@gmail.com>

;;; Commentary:
;;
;; The welcome screen's own settings language.
;;
;; heill reads its own configuration; it does not ask a shell to evaluate one
;; for it.  A settings file is Scheme that imports this module and says what the
;; screen is:
;;
;;   (use-modules (heill config))
;;
;;   (heill!
;;    #:title "Heill!"
;;    #:greeting "Welcome to the Heks-Linux session"
;;    #:skin (skin #:background "#161a24" #:accent "#7aa2f7")
;;    #:sections
;;    (list
;;     (section #:title "Start here"
;;              #:rows (list (row #:label "Open the launcher"
;;                                #:hint "Super+Space"
;;                                #:icon "system-search-symbolic"
;;                                #:command "hittir --launcher")))))
;;
;; Every constructor returns the plain alist the Rust side decodes, so this
;; module is the whole contract: no field is added in Rust that a settings file
;; cannot name, and a key this page does not know still travels in the alist.
;;
;; The callback shape is the one the other programs of this desktop use:
;; `heill!' writes the screen, `heill-snapshot->alist' answers it, and
;; `reset-heill!' is what the reader calls before it evaluates a file, so a file
;; that sets only some of what a previous one set cannot inherit the rest.
;;
;; Two defaults worth knowing, because they are the two everyone changes.  A
;; skin with no `foreground' takes whichever ink reads against its own
;; background, measured by the Rust side rather than guessed here.  And a
;; section's rows are drawn in the order a file lists them, so the first row is
;; the first thing a person can click.
;;
;; The screen is not where dismissal lives.  Ticking the footer's checkbox
;; writes a marker under `$XDG_STATE_HOME/heill', which is machine state rather
;; than configuration: a settings file may say `#:show-at-login #f' for a
;; machine that never wants the screen, and the checkbox says it for the login
;; after this one.

;;; Code:

(define-module (heill config)
  #:export (heill!
            heill-snapshot->alist
            reset-heill!
            skin
            section
            row))

;; ---------------------------------------------------------------------------
;; Keywords and alists
;; ---------------------------------------------------------------------------

;; The value a keyword that was not given holds.  A plain `#f' cannot be it: a
;; settings file is allowed to say `#:dismiss #f' and mean it.
(define %unset (list 'unset))

(define (key->symbol key)
  "Return KEY, a keyword, symbol or string, as a symbol."
  (cond ((keyword? key) (keyword->symbol key))
        ((symbol? key) key)
        ((string? key) (string->symbol key))
        (else (string->symbol (simple-format #f "~a" key)))))

(define (alist-set alist key value)
  "Return ALIST with KEY bound to VALUE, in one place, at the front."
  (cons (cons key value)
        (let loop ((rest alist))
          (cond ((null? rest) '())
                ((eq? (caar rest) key) (loop (cdr rest)))
                (else (cons (car rest) (loop (cdr rest))))))))

;; ---------------------------------------------------------------------------
;; The skin
;; ---------------------------------------------------------------------------

(define* (skin #:key
               (background "#161a24")
               (foreground #f)
               (accent "#7aa2f7")
               (border-color "rgba(255, 255, 255, 0.10)")
               (veil "rgba(0, 0, 0, 0.45)")
               (radius 20)
               (opacity 0.95)
               (font #f)
               (font-size "11pt")
               #:allow-other-keys)
  "Describe the material the card is drawn with.

BACKGROUND, ACCENT, BORDER-COLOR and VEIL are CSS colours.  FOREGROUND is the
ink; `#f' means the card takes whichever ink reads against BACKGROUND, which is
what lets a generated palette name only its own background.  VEIL is the wash
between the desktop and the card, so the card reads as modal.

RADIUS is the corner in pixels, between 0 and 48.  OPACITY is how opaque the
card is, between 0 and 1; the compositor blurs what shows through it.  FONT and
FONT-SIZE are a CSS family and size; with no FONT the desktop's own face is
used, which is what the session's fontconfig already decided.

Every default here is the value `heill::skin::Skin::default' holds, so a
settings file that names one key changes one thing."
  (list (cons 'background background)
        (cons 'foreground foreground)
        (cons 'accent accent)
        ;; The keys the Rust decoder spells with an underscore keep that
        ;; spelling here, so there is one name on the wire and a keyword that
        ;; reads well in Scheme.
        (cons 'border_color border-color)
        (cons 'veil veil)
        (cons 'radius radius)
        (cons 'opacity opacity)
        (cons 'font font)
        (cons 'font_size font-size)))

;; ---------------------------------------------------------------------------
;; Sections and rows
;; ---------------------------------------------------------------------------

(define* (row #:key
              (label "")
              (hint #f)
              (description #f)
              (icon #f)
              (command #f)
              (url #f)
              #:allow-other-keys)
  "Describe one row: what it says, and what it does.

LABEL is the line a person reads.  DESCRIPTION is a sentence under it, and HINT
is the chord that does the same thing from the keyboard, drawn as a keycap -
so a row teaches the binding it is a shortcut for.  ICON is a symbolic icon
name; a theme without it draws the row without one.

COMMAND is a shell line, run with sh -c in a session of its own; URL is an
address, opened by the desktop's default handler.  A row names one of the two -
COMMAND wins if it names both - and a row that names neither is left out of the
screen and reported by `heill --check-config'."
  (list (cons 'label label)
        (cons 'hint hint)
        (cons 'description description)
        (cons 'icon icon)
        (cons 'command command)
        (cons 'url url)))

(define* (section #:key (title #f) (description #f) (rows '()) #:allow-other-keys)
  "Describe one group of rows.

TITLE is the heading above them and DESCRIPTION the sentence under it.  ROWS
are `(row ...)' forms, drawn in the order they are listed.  A section with no
row a card can draw is left out of the screen rather than drawn empty."
  (list (cons 'title title)
        (cons 'description description)
        (cons 'rows (if (list? rows) rows '()))))

;; ---------------------------------------------------------------------------
;; The built-in screen
;; ---------------------------------------------------------------------------

;; What a machine with no settings file is greeted with: the wordmark, and three
;; rows that are true of every desktop heill runs on.  A session that renders its
;; own settings file replaces all of it; this is what the first login looks like
;; before there is a session to render one.
(define (default-screen)
  (list (cons 'title "Heill!")
        (cons 'greeting "Welcome to your session.")
        (cons 'subtitle
              "Heill is Old Norse for hail, and for being whole.")
        (cons 'skin (skin))
        (cons 'sections
              (list (section #:title "Where to go from here"
                             #:description
                             "Each row does what it says, and the chord beside it does the same from the keyboard."
                             #:rows
                             (list (row #:label "Edit this screen"
                                        #:icon "document-edit-symbolic"
                                        #:description
                                        "It is a Scheme file, and heill evaluates it itself."
                                        #:command
                                        "sh -c '${EDITOR:-xdg-open} \"${XDG_CONFIG_HOME:-$HOME/.config}/heill/settings.scm\"'")
                                   (row #:label "Guile, the language behind this screen"
                                        #:icon "text-x-generic-symbolic"
                                        #:url "https://www.gnu.org/software/guile/")
                                   (row #:label "Wayland, the protocol under it"
                                        #:icon "video-display-symbolic"
                                        #:url "https://wayland.freedesktop.org/")))))
        (cons 'dismiss "Never show this again")
        (cons 'close "Let's go")
        (cons 'width 780)
        (cons 'height 760)
        ;; The keys Rust spells with an underscore keep that spelling.
        (cons 'show_at_login #t)
        (cons 'extra_css "")))

;; ---------------------------------------------------------------------------
;; The entry point
;; ---------------------------------------------------------------------------

(define *screen* (default-screen))

(define* (heill!
          #:key
          (title %unset)
          (greeting %unset)
          (subtitle %unset)
          (skin %unset)
          (sections %unset)
          (dismiss %unset)
          (close %unset)
          (width %unset)
          (height %unset)
          (show-at-login %unset)
          (extra-css %unset)
          #:allow-other-keys)
  "Say what this screen is.

Every key is optional, and one that is left out keeps what the built-in screen
had, so a file can change one thing.  TITLE is the wordmark; GREETING the line
under it; SUBTITLE the quieter line under that.  SKIN is a `(skin ...)' record
and SECTIONS a list of `(section ...)' ones.

DISMISS is the footer checkbox's label, or `#f' for no checkbox at all.  CLOSE
is the footer button's label.  WIDTH and HEIGHT are the card's largest size in
pixels, which is a cap rather than a promise: the card grows with its rows.

SHOW-AT-LOGIN is whether a session should draw this screen at all; `#f' is a
settings file saying this machine does not want it, which is a render and not
the checkbox.  EXTRA-CSS is appended to the card's stylesheet last, for the
things a skin does not name."
  (define (set!* key value)
    (unless (eq? value %unset)
      (set! *screen* (alist-set *screen* key value))))

  (set!* 'title title)
  (set!* 'greeting greeting)
  (set!* 'subtitle subtitle)
  (set!* 'skin skin)
  (set!* 'sections sections)
  (set!* 'dismiss dismiss)
  (set!* 'close close)
  (set!* 'width width)
  (set!* 'height height)
  (set!* 'show_at_login (and show-at-login #t))
  (set!* 'extra_css extra-css)
  (heill-snapshot->alist))

(define (heill-snapshot->alist)
  "Return the configured screen as the alist the Rust reader decodes.

This is the one answer the program asks for: the words, the skin, the sections
and the footer."
  *screen*)

(define (reset-heill!)
  "Forget every `heill!' call and return the built-in screen.

The reader calls this before it evaluates a settings file, so a file that sets
only some of what a previous one set cannot inherit the rest."
  (set! *screen* (default-screen))
  (heill-snapshot->alist))

;;; config.scm ends here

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
;;                                #:keywords '("apps" "search")
;;                                #:command "hittir --launcher")))))
;;
;; Every constructor returns the plain alist the Rust side decodes, so this
;; module is the whole contract: no field is added in Rust that a settings file
;; cannot name.
;;
;; The constructors are written with `#:rest' rather than `#:key' for one
;; reason: a keyword a constructor does not know is collected instead of
;; silently dropped, so `heill --check-config' can name the typo that would
;; otherwise be a setting doing nothing.  That is why every one of them carries
;; an `unknown' entry, and why a misspelt #:accsent is a finding rather than a
;; shrug.
;;
;; The window's behaviour keys are the ones worth knowing.  `#:timeout' closes
;; the card after that many seconds, and any hand on the keyboard or the pointer
;; stops the clock - a welcome screen may hurry, it may not disappear while
;; somebody is reading it.  A row's `#:once' hides it after it has been run, so
;; the manual is offered on the first login and not on the hundredth.  And
;; `#:keywords' is what the filter finds a row by, for the words a label does
;; not say: a row called "Pick a palette" is found by "colour" or "theme".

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

(define (option-ref options key default)
  "Return the value of KEY in the flat keyword list OPTIONS, or DEFAULT.

A keyword with no value after it is a malformed call, and it reads as DEFAULT
rather than as the keyword beside it."
  (let loop ((rest options))
    (cond ((null? rest) default)
          ((null? (cdr rest)) default)
          ((eq? (car rest) key) (cadr rest))
          (else (loop (cddr rest))))))

(define (option-given? options key)
  "Return whether KEY was passed in OPTIONS at all."
  (let loop ((rest options))
    (cond ((null? rest) #f)
          ((null? (cdr rest)) #f)
          ((eq? (car rest) key) #t)
          (else (loop (cddr rest))))))

(define (option-unknown options known)
  "Return the keywords in OPTIONS that are not in KNOWN, as symbols.

This is the report a typo turns into: `#:accsent' is a setting doing nothing,
and a screen that silently ignores it is a screen that lies about what it read."
  (let loop ((rest options) (unknown '()))
    (cond ((null? rest) (reverse unknown))
          ((null? (cdr rest)) (reverse unknown))
          ((memq (car rest) known) (loop (cddr rest) unknown))
          (else (loop (cddr rest) (cons (key->symbol (car rest)) unknown))))))

(define (alist-set alist key value)
  "Return ALIST with KEY bound to VALUE, in one place, at the front."
  (cons (cons key value)
        (let loop ((rest alist))
          (cond ((null? rest) '())
                ((eq? (caar rest) key) (loop (cdr rest)))
                (else (cons (car rest) (loop (cdr rest))))))))

(define (alist-ref alist key default)
  "Return the value ALIST holds under KEY, or DEFAULT."
  (let ((entry (assq key alist)))
    (if entry (cdr entry) default)))

;; ---------------------------------------------------------------------------
;; The skin
;; ---------------------------------------------------------------------------

(define %skin-keys
  '(#:background #:foreground #:accent #:border-color #:veil #:radius
    #:opacity #:font #:font-size))

(define* (skin #:rest options)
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
  (list (cons 'background (option-ref options #:background "#161a24"))
        (cons 'foreground (option-ref options #:foreground #f))
        (cons 'accent (option-ref options #:accent "#7aa2f7"))
        ;; The keys the Rust decoder spells with an underscore keep that
        ;; spelling here, so there is one name on the wire and a keyword that
        ;; reads well in Scheme.
        (cons 'border_color
              (option-ref options #:border-color "rgba(255, 255, 255, 0.10)"))
        (cons 'veil (option-ref options #:veil "rgba(0, 0, 0, 0.45)"))
        (cons 'radius (option-ref options #:radius 20))
        (cons 'opacity (option-ref options #:opacity 0.95))
        (cons 'font (option-ref options #:font #f))
        (cons 'font_size (option-ref options #:font-size "11pt"))
        (cons 'unknown (option-unknown options %skin-keys))))

;; ---------------------------------------------------------------------------
;; Sections and rows
;; ---------------------------------------------------------------------------

(define %row-keys
  '(#:label #:description #:hint #:icon #:command #:url #:keywords #:badge
    #:once))

(define* (row #:rest options)
  "Describe one row: what it says, and what it does.

LABEL is the line a person reads.  DESCRIPTION is a sentence under it, and HINT
is the chord that does the same thing from the keyboard, drawn as a keycap -
so a row teaches the binding it is a shortcut for.  ICON is a symbolic icon
name; a theme without it draws the row without one.

COMMAND is a shell line, run with sh -c in a session of its own; URL is an
address, opened by the desktop's default handler.  A row names one of the two -
COMMAND wins if it names both - and a row that names neither is left out of the
screen and reported by `heill --check-config'.

KEYWORDS is a list of words the filter finds the row by, for what the label does
not say: a row called Pick a palette is found by colour or theme.  BADGE is a
small pill drawn beside the label - the word new on a row a machine has just
started offering, and nothing on the rest.

ONCE hides the row after it has been run, so a screen can offer the manual on
the first login and stop offering it afterwards.  The answer is kept under
$XDG_STATE_HOME/heill, and `heill --reset-used' brings the rows back."
  (list (cons 'label (option-ref options #:label ""))
        (cons 'description (option-ref options #:description #f))
        (cons 'hint (option-ref options #:hint #f))
        (cons 'icon (option-ref options #:icon #f))
        (cons 'command (option-ref options #:command #f))
        (cons 'url (option-ref options #:url #f))
        (cons 'keywords
              (let ((keywords (option-ref options #:keywords '())))
                (if (list? keywords) keywords '())))
        (cons 'badge (option-ref options #:badge #f))
        (cons 'once (if (option-ref options #:once #f) #t #f))
        (cons 'unknown (option-unknown options %row-keys))))

(define %section-keys '(#:title #:description #:rows))

(define* (section #:rest options)
  "Describe one group of rows.

TITLE is the heading above them and DESCRIPTION the sentence under it.  ROWS
are `(row ...)' forms, drawn in the order they are listed.  A section with no
row a card can draw is left out of the screen rather than drawn empty."
  (list (cons 'title (option-ref options #:title #f))
        (cons 'description (option-ref options #:description #f))
        (cons 'rows
              (let ((rows (option-ref options #:rows '())))
                (if (list? rows) rows '())))
        (cons 'unknown (option-unknown options %section-keys))))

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
              (list (section
                     #:title "Where to go from here"
                     #:description
                     "Each row does what it says, and the chord beside it does the same from the keyboard."
                     #:rows
                     (list (row #:label "Edit this screen"
                                #:icon "document-edit-symbolic"
                                #:description
                                "It is a Scheme file, and heill evaluates it itself."
                                #:keywords '("settings" "scheme" "config")
                                #:command
                                "sh -c '${EDITOR:-xdg-open} \"${XDG_CONFIG_HOME:-$HOME/.config}/heill/settings.scm\"'")
                           (row #:label "Guile, the language behind this screen"
                                #:icon "text-x-generic-symbolic"
                                #:keywords '("lisp" "manual" "docs")
                                #:url "https://www.gnu.org/software/guile/")
                           (row #:label "Wayland, the protocol under it"
                                #:icon "video-display-symbolic"
                                #:keywords '("compositor" "docs")
                                #:url "https://wayland.freedesktop.org/")))))
        (cons 'dismiss "Never show this again")
        (cons 'close "Let's go")
        (cons 'width 780)
        (cons 'height 760)
        ;; Zero is off.  A countdown is for a screen a person asked to be shown
        ;; at login, not for one they opened themselves.
        (cons 'timeout 0)
        ;; The keys Rust spells with an underscore keep that spelling.
        (cons 'show_at_login #t)
        (cons 'extra_css "")
        (cons 'unknown '())))

;; ---------------------------------------------------------------------------
;; The entry point
;; ---------------------------------------------------------------------------

(define *screen* (default-screen))

(define %screen-keys
  '(#:title #:greeting #:subtitle #:skin #:sections #:dismiss #:close #:width
    #:height #:timeout #:show-at-login #:extra-css))

(define (wire-key key)
  "Return the symbol KEY travels to the Rust reader as."
  (case key
    ((#:show-at-login) 'show_at_login)
    ((#:extra-css) 'extra_css)
    (else (key->symbol key))))

(define* (heill! #:rest options)
  "Say what this screen is.

Every key is optional, and one that is left out keeps what the built-in screen
had, so a file can change one thing.  TITLE is the wordmark; GREETING the line
under it; SUBTITLE the quieter line under that.  SKIN is a `(skin ...)' record
and SECTIONS a list of `(section ...)' ones.

DISMISS is the footer checkbox's label, or `#f' for no checkbox at all.  CLOSE
is the footer button's label.  WIDTH and HEIGHT are the card's largest size in
pixels, which is a cap rather than a promise: the card grows with its rows.

TIMEOUT closes the screen that many seconds after it appears; zero is off, and
any key, click or scroll stops the clock.  SHOW-AT-LOGIN is whether a session
should draw this screen at all; `#f' is a settings file saying this machine does
not want it, which is a render and not the checkbox.  EXTRA-CSS is appended to
the card's stylesheet last, for the things a skin does not name."
  (for-each (lambda (key)
              (let ((value (option-ref options key %unset)))
                (unless (eq? value %unset)
                  (set! *screen*
                        (alist-set *screen* (wire-key key)
                                   ;; A boolean said out loud: anything truthy
                                   ;; is #t, and the renderer reads a boolean
                                   ;; rather than a keyword or a number.
                                   (if (eq? key #:show-at-login)
                                     (if value #t #f)
                                     value))))))
            %screen-keys)
  (let ((unknown (option-unknown options %screen-keys)))
    (unless (null? unknown)
      (set! *screen*
            (alist-set *screen* 'unknown
                       (append (alist-ref *screen* 'unknown '()) unknown)))))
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

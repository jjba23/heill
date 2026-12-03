;; heill -- a welcome screen for Wayland desktops, in Rust, GTK4 and GNU Guile Scheme
;;
;; SPDX-License-Identifier: MIT

(use-modules (guix packages)
             (guix gexp)
             (guix git-download)
             (guix import crate)
             (guix build-system cargo)
             ((guix licenses)
              #:prefix license:)
             (gnu packages freedesktop)
             (gnu packages glib)
             (gnu packages gtk)
             (gnu packages guile)
             (gnu packages pkg-config))

(define %source-dir
  (dirname (current-filename)))

(define-public heill
  (package
    (name "heill")
    (version "0.2.0")
    (source
     (local-file %source-dir
                 #:recursive? #t
                 #:select? (git-predicate %source-dir)))
    (build-system cargo-build-system)
    (arguments
     '(#:cargo-package-crates '()
       #:install-source? #f
       #:tests? #t
       #:phases
       (modify-phases %standard-phases
         (replace 'check
           (lambda* (#:key tests? #:allow-other-keys)
             (when tests?
               (setenv "HOME" (getcwd))
               (setenv "XDG_RUNTIME_DIR" (getcwd))
               ;; A test binary would otherwise compile the settings module
               ;; into the developer's cache and say so on stderr.
               (setenv "GUILE_AUTO_COMPILE" "0")
               (invoke "cargo" "test" "--locked"))))
         (replace 'install
           (lambda* (#:key outputs #:allow-other-keys)
             (let ((out (assoc-ref outputs "out")))
               (install-file "target/release/heill"
                             (string-append out "/bin"))
               ;; The program reads this module at run time, and it is the whole
               ;; contract between a settings file and the screen.
               (install-file "scheme/heill/config.scm"
                             (string-append out
                                            "/share/guile/site/3.0/heill"))
               (install-file "README.org"
                             (string-append out "/share/doc/heill"))
               (install-file "NEWS.org"
                             (string-append out "/share/doc/heill"))
               (install-file "docs/heill-banner.svg"
                             (string-append out "/share/doc/heill/docs"))
               (install-file "docs/screenshot.png"
                             (string-append out "/share/doc/heill/docs"))
               (install-file "docs/demo.gif"
                             (string-append out "/share/doc/heill/docs"))
               (install-file "docs/index.org"
                             (string-append out "/share/doc/heill/docs"))
               (install-file "docs/configuration.org"
                             (string-append out "/share/doc/heill/docs"))
               (install-file "docs/integration.org"
                             (string-append out "/share/doc/heill/docs"))
               (install-file "LICENSE"
                             (string-append out "/share/licenses/heill"))))))))
    (native-inputs (list guile-3.0 pkg-config))
    (inputs
     (append
      (cargo-inputs-from-lockfile "Cargo.lock")
      (list gtk gtk4-layer-shell guile-3.0 wayland)))
    (home-page "https://github.com/jjba23/heill")
    (synopsis "Welcome screen for Wayland desktops")
    (description
     "Heill draws the first screen a session shows: a layer-shell card over a
wash of the desktop, with a greeting, sections of rows that each run a command
or open an address, and a footer whose checkbox ends it for good.  The words,
the material and the rows are a GNU Guile Scheme file the program evaluates
itself with libguile, so a session can render one and a person can write one by
hand.  Dismissal is machine state under $XDG_STATE_HOME, which a render never
undoes.")
    (license license:expat)))

heill

//! Test-only windows that each break one layout check, and pass it once `fixed` is set
//! (`specs/003-ui-test-harness.md`, HT-2, and `specs/005-browse-screen.md`, UT-2, UT-3 and the
//! fit rules).

slint::slint! {
    #[edition = "1.19"]
    export component ClippedText inherits Window {
        in property <bool> fixed;
        background: black;

        card := Rectangle {
            x: 10px;
            y: 10px;
            width: 200px;
            height: 40px;
            background: #333;

            label := Text {
                x: 10px;
                y: root.fixed ? 10px : 30px;
                width: 180px;
                height: 20px;
                text: "Clipped";
                color: white;
            }
        }
    }
}

slint::slint! {
    #[edition = "1.19"]
    export component OverlappingSiblings inherits Window {
        in property <bool> fixed;
        background: black;

        HorizontalLayout {
            spacing: root.fixed ? 0px : -20px;

            first := Rectangle {
                background: red;
            }

            second := Rectangle {
                background: blue;
            }
        }
    }
}

slint::slint! {
    #[edition = "1.19"]
    export component ElidedLabel inherits Window {
        in property <bool> fixed;
        out property <string> label-text: "A label of thirty characters!!";
        background: black;

        label := Text {
            x: 10px;
            y: 10px;
            width: root.fixed ? 600px : 60px;
            height: 40px;
            text: root.label-text;
            color: white;
        }
    }
}

slint::slint! {
    #[edition = "1.19"]
    export component SplitWord inherits Window {
        in property <bool> fixed;
        out property <string> word: "Unbreakable";
        background: black;

        label := Text {
            x: 10px;
            y: 10px;
            width: 60px;
            height: 80px;
            text: root.word;
            font-size: 20px;
            color: white;
            wrap: root.fixed ? no-wrap : word-wrap;
            overflow: elide;
        }
    }
}

slint::slint! {
    #[edition = "1.19"]
    export component SmallTapArea inherits Window {
        in property <bool> fixed;
        background: black;

        tap-area := TouchArea {
            x: 10px;
            y: 10px;
            width: (root.fixed ? 48px : 47px) * (root.height / 800px);
            height: self.width;
        }
    }
}

slint::slint! {
    #[edition = "1.19"]
    export component CutFocus inherits Window {
        in property <bool> fixed;
        out property <float> focus-scale: 1.06;
        out property <length> shadow-blur: 8px;
        out property <length> shadow-y: 4px;
        background: black;

        clip-box := Rectangle {
            x: 10px;
            y: 10px;
            width: 200px;
            height: 100px;
            background: #333;
            clip: true;

            focused := Rectangle {
                x: root.fixed ? 20px : 0px;
                y: 20px;
                width: 100px;
                height: 50px;
                background: white;
                transform-scale: root.focus-scale;
                drop-shadow-blur: root.shadow-blur;
                drop-shadow-offset-y: root.shadow-y;
                drop-shadow-color: #00000099;
            }
        }
    }
}

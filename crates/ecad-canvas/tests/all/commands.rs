//! The drawing and editing commands, by parameters and by asking.

use ecad_canvas::session::Session;
use serde_json::{Value, json};

use crate::session::same;

/// Four lines away from the rest of the page, so small windows pick them alone.
const LINES: &str = "line 1000,0 1010,0 1010,10 1000,10 c";

#[test]
fn erase_and_oops() {
    same(
        "erase_and_oops",
        &format!(
            "{LINES}
        erase w 999,-1 1011,5
        
        :esc
        erase w 990,-10 1020,20
        
        oops
        oops
        e all
        
        oops
        u
        u
        :run erase {{\"handles\": []}}
        select l
        
        delete
        oops
        erase
        "
        ),
    );
}

#[test]
fn move_and_copy() {
    same(
        "move_and_copy",
        &format!(
            "{LINES}
        move w 990,-10 1020,20
        
        :at 1003,4
        1000,0
        :at 1007,9
        @5,5
        m p
        
        d
        1,2
        m p
        
        3,4
        
        m p
        
        d
        
        copy w 990,-10 1050,50
        
        1000,0
        :at 1100,30
        1100,0
        1200,0
        u
        u
        a
        1
        4
        f
        a
        f
        1300,0
        a 3
        @10,10
        
        copy l
        
        o s
        0,0 3,3
        copy l
        
        m
        0,0 3,3 4,4
        
        copy l
        
        o m
        7,8
        
        copy l
        
        0,0 1,1 e
        copy all
        
        0,0 10,10
        e
        u
        :run move {{\"delta\": [1,1]}}
        select l
        
        :run move {{\"delta\": [1,1]}}
        :run move {{\"from\": [1,1], \"to\": [4,4]}}
        :run move {{\"from\": [1,1]}} # fails
        :run copy {{\"delta\": [1,1], \"count\": 3}}
        :run copy {{\"delta\": [1,1], \"count\": 0}} # fails"
        ),
    );
}

#[test]
fn rotate_scale_and_mirror() {
    same(
        "rotate_scale_and_mirror",
        &format!(
            "{LINES}
        rotate w 990,-10 1020,20
        
        1000,0
        :at 1005,5
        30
        rotate p
        
        1000,0
        
        rotate p
        
        1000,0 c # said
        nonsense
        1000,5
        rotate p
        
        1000,0 r
        :at 1000,40
        0,0 10,10
        :at 1000,50
        90
        rotate p
        
        1000,0 r
        45 p
        :at 3,3
        0,0 # band
        :at 7,1 # band
        0,0 # band
        5,1
        rotate p
        
        1000,0 r
        
        
        scale p
        
        1000,0
        :at 1002,0
        2
        scale p
        
        1000,0 -1
        0
        
        scale p
        
        1000,0 r
        0,0
        :at 4,4
        10,0
        :at 1000,20
        c
        20
        scale p
        
        1000,0 r
        
        p
        0,0
        :at 0,3
        0,0.5
        scale p
        
        1000,0 r 2
        
        :run select {{\"clear\": true}}
        scale all
        
        0,0 2
        rotate all
        
        0,0 33
        mirror all
        
        0,0
        :at 40,60
        0,0
        10,30
        
        mirror p
        
        0,0 10,0 y
        :run rotate {{\"base\": [0,0]}} # fails
        selectall
        :run rotate {{\"base\": [0,0], \"angle\": 10}}
        :run rotate {{\"base\": [0,0], \"angle\": 10, \"copy\": true}}
        :run scale {{\"base\": [0,0], \"factor\": 0.5}}
        :run scale {{\"base\": [0,0], \"factor\": -1}} # fails
        :run mirror {{\"p1\": [0,0], \"p2\": [0,1], \"erase\": true}}
        :run mirror {{\"p1\": [0,0], \"p2\": [0,0]}} # fails"
        ),
    );
}

#[test]
fn stretch() {
    same(
        "stretch",
        &format!(
            "{LINES}
        pline 1100,0 1120,0 a 1120,20 l 1100,20 c
        circle 1110,40 5
        stretch 1015,15 1005,-5
        
        1000,0
        :at 1020,3
        1030,0
        s 1130,-10 1115,25
        
        0,0 @10,5
        s wp 1105,-5 1140,-5 1140,60 1105,60 # band
        
        d 3,4
        s c 1105,-5 1140,60
        r w 1105,30 1115,50
        
        d 3,4
        s 1000,10
        
        d 0,5
        s f 990,5 1200,5 # band
        
        d
        
        s
        "
        ),
    );
    same(
        "stretch-2",
        &format!(
            "{LINES}
        :run stretch {{\"window\": [[1005,-5],[1015,15]], \"delta\": [5,1]}}
        :run stretch {{\"polygon\": [[1005,-5],[1050,-5],[1015,15]], \"from\": [0,0], \"to\": [5,1]}}
        :run stretch {{\"fence\": [[1005,-5],[1005,15]], \"delta\": [5,1]}}
        :run stretch {{\"fence\": [[1005,-5]], \"delta\": [5,1]}} # fails
        :run stretch {{\"window\": [[-500,-500],[40,40]], \"delta\": [5,1]}}
        :run stretch {{\"window\": [[-500,-500],[500,500]], \"delta\": [5,1]}}
        :run stretch {{\"delta\": [5,1]}} # fails"
        ),
    );
}

#[test]
fn cut_copy_and_paste() {
    same(
        "cut_copy_and_paste",
        &format!(
            "pasteclip # fails
        copyclip
        :esc
        {LINES}
        select w 990,-10 1020,20
        
        copyclip
        :run pasteclip {{\"at\": [2000,0]}}
        pasteclip
        :at 2100,50
        2100,0
        cutclip
        u
        copybase
        1000,0
        p
        
        select l
        
        :run copybase {{\"base\": [1010,0]}}
        :new
        :run pasteclip {{}}
        :run pasteclip {{\"at\": [50,50]}}
        select all
        
        cutclip
        pasteclip 0,0
        copybase 5,5
        l
        
        pasteclip 0,0"
        ),
    );
    // The whole page, with its layers, styles and symbols, into an empty one and again into its own.
    same(
        "cut_copy_and_paste-2",
        "selectall\ncopyclip\n:run pasteclip {}\n:new\n:run pasteclip {}\n:run pasteclip {\"at\": [0,0]}\nu\nselectall\ncutclip",
    );
}

#[test]
fn polyline() {
    same(
        "polyline",
        "pline 0,0 10,0
        :at 20,3
        w 1 2
        10,10
        h
        1
        0,10
        l 5
        l
        :at -5,30
        -5,30
        u
        a
        :at 3,33
        5,40
        cl
        pl
        1,1

        pline 0,0 u 0,0 5,0 a
        a 90
        :at 9,9
        15,5
        a 90 ce
        :at 3,3
        15,10
        a -60 r 4

        a 90 r
        :at 40,40
        20,20
        30
        ce 0,20
        :at 9,30
        5,30
        ce 0,20 a 45
        ce 0,20 l 3
        d
        :at 7,7
        0,50
        :at 8,40
        20,40
        d 45 30,60
        r 30
        :at 40,60
        45,62
        r -30 a 60
        :at 50,50

        s 60,60
        :at 70,40
        70,50
        s

        u
        u
        l
        99,99

        pline 0,0
        a
        s 5,5
        0,5
        ce

        xyz
        u
        u
        u
        w -1
        3
        0,0 10,0

        :run pline {\"vertices\": [[0,0],[5,0],{\"p\": [9,9], \"bulge\": 0.5}], \"closed\": true}
        :run pline {\"vertices\": [{\"p\": [0,0], \"startWidth\": 1, \"endWidth\": 2},[5,0]]}
        :run pline {\"vertices\": [[0,0],[5,0]], \"width\": 0}
        :run pline {\"vertices\": [[0,0]]} # fails
        :run pline {\"vertices\": [[0,0],[5,0]], \"width\": -1} # fails",
    );
}

#[test]
fn circle() {
    same(
        "circle",
        "circle 100,100
        :at 103,104
        5
        c 100,100

        c 0,0 d
        :at 0,8
        12
        c 0,0 0,0
        3,4
        c 0,0 abc
        -3
        :esc
        c 3p 0,0
        :at 3,3
        10,0
        :at 3,3
        20,0
        5,5
        c 2p
        0,0
        :at 7,0
        10,0
        c

        line 1000,0 1100,0

        line 1000,0 1000,100

        circle 1200,100 20
        c t 1050,0
        :at 1000,40
        1000,50
        :at 1010,60
        15
        c t 1050,0 1220,100 30
        c t 1050,0 1000,50 5000,5000
        c t 700,700
        1050,0 1000,50 0
        1
        c t 1050,0 1050,0 3
        :run circle {\"center\": [0,0], \"radius\": 4}
        :run circle {\"center\": [0,0], \"diameter\": 4}
        :run circle {\"p1\": [0,0], \"p2\": [4,0]}
        :run circle {\"p1\": [0,0], \"p2\": [4,0], \"p3\": [4,5]}
        :run circle {\"center\": [0,0], \"radius\": -4} # fails
        :run circle {\"p1\": [0,0], \"p2\": [4,0], \"p3\": [8,0]} # fails
        :run circle {\"center\": [0,0]} # fails
        :run circle {} # fails",
    );
}

#[test]
fn arc() {
    same(
        "arc",
        "arc 0,0
        :at 5,5
        5,5
        :at 9,1
        10,0
        a

        :at 20,10
        20,10
        a c 0,0
        :at 5,0
        5,0
        :at 0,9
        0,9
        a c 0,0 5,0 a
        :at 3,3
        90
        a c 0,0 5,0 a -90
        a c 0,0 5,0 l
        :at 3,3
        4
        a 5,0 c 0,0
        :at 3,3
        0,5
        a 5,0 c 0,0 a
        :at 0,-5
        0,-5
        a 5,0 c 0,0 l -4
        a 0,0 e 10,0
        :at 5,-9
        5,-9
        a 0,0 e 10,0 a
        :at 5,5
        60
        a 0,0 e 10,0 d
        :at 0,5
        90
        a 0,0 e 10,0 r
        :at 5,5
        2
        -8
        a 0,0 5,0 10,0
        10,1
        a

        xyz
        :esc
        line 0,0 10,0

        a

        10,0
        20,0
        20,5
        :run arc {\"p1\": [0,0], \"p2\": [5,5], \"p3\": [10,0]}
        :run arc {\"center\": [0,0], \"radius\": 5, \"start\": 0, \"end\": 90}
        :run arc {\"start\": [5,0], \"center\": [0,0], \"end\": [0,5]}
        :run arc {\"start\": [0,0], \"center\": [0,0], \"end\": [0,5]} # fails
        :run arc {\"center\": [0,0], \"radius\": -5, \"start\": 0, \"end\": 90} # fails
        :run arc {} # fails",
    );
}

#[test]
fn rectangle() {
    same(
        "rectangle",
        "rec 0,0
        :at 5,4
        10,8
        rec c 1 2 20,0
        :at 30,9
        30,9
        rec
        20,20 15,12
        rec 0,0 1,1
        rec f 1 40,0
        :at 30,9
        30,9
        rec w 0.5 0,20 10,30
        rec f 0 ce 0,0
        :at 5,4
        5,4
        rec 0,0 a

        l 10
        rec 0,0 a 50 w
        5
        rec f 1 0,0 a 50 l 10
        rec c 1
        2
        0,0 a -1
        60

        4
        rec 0,0 d 20 5
        :at -3,4
        -3,4
        rec 0,0 r
        :at 3,3
        30
        :at 8,8
        8,8
        rec
        0,0 r 5,5 9,20
        rec 0,0 r p 1,1
        :at 1,9
        1,9 9,20
        rec 0,0 r 0 10,0
        10,5
        rec abc
        :esc
        :run rectang {\"p1\": [0,0], \"p2\": [10,5]}
        :run rectang {\"p1\": [0,0], \"p2\": [10,5], \"center\": true, \"rotation\": 30, \"width\": 1}
        :run rectang {\"p1\": [0,0], \"p2\": [-10,5], \"fillet\": 1, \"chamfer\": [1,1]}
        :run rectang {\"p1\": [0,0], \"p2\": [-10,-5], \"chamfer\": [1,2]}
        :run rectang {\"p1\": [0,0], \"dimensions\": [5,6], \"p2\": [-1,1]}
        :run rectang {\"p1\": [0,0], \"dimensions\": [5,6]}
        :run rectang {\"p1\": [0,0], \"area\": 50, \"length\": 5, \"chamfer\": [1,2]}
        :run rectang {\"p1\": [0,0], \"area\": 50, \"breadth\": 5}
        :run rectang {\"p1\": [0,0], \"area\": 50} # fails
        :run rectang {\"p1\": [0,0], \"p2\": [10,0]} # fails
        :run rectang {\"p1\": [0,0], \"p2\": [10,5], \"chamfer\": [-1,1]} # fails",
    );
}

#[test]
fn revision_cloud() {
    same(
        "revision_cloud",
        "revcloud 1000,0
        :at 1050,40
        1060,50
        revcloud p 1000,0
        :at 1050,40
        1100,0
        :at 1050,40
        1050,40
        u
        1100,100 1000,100

        revcloud f 1000,0
        :at 1050,40
        1100,0 1100,100

        revcloud f s c 1000,0 1100,0 1100,100 # band

        revcloud 1000,0 1000,0
        1000,30
        :esc
        circle 1200,0 40
        revcloud

        1240,0 y
        circle 1400,0 40
        revcloud o 1440,0

        revcloud o 1700,1700
        37,11
        :esc
        :run revcloud {\"p1\": [0,0], \"p2\": [50,60], \"arcLength\": 5}
        :run revcloud {\"points\": [[0,0],[50,60],[100,0],[0,0]], \"arcLength\": 5, \"reverse\": true}
        :run revcloud {\"freehand\": [[0,0],[50,60],[100,0]], \"arcLength\": 7, \"style\": \"calligraphy\"}
        :run revcloud {\"points\": [[0,0],[50,60]]} # fails
        :run revcloud {} # fails",
    );
}

#[test]
fn text_and_its_words() {
    same(
        "text_and_its_words",
        "text 1000,0
        5
        30
        One line of text
        and another

        dt 1000,100
        :at 1000,103
        1000,103
        1010,110
        T

        text j mc
        1000,200

        :at 4,4

        Middle 2

        text j tr 1000,250 -1
        4 0
        Right

        ed 1000,3000
        1001,1
        New words
        m s
        1003,101
        Now this
        ed

        ed 1001,1 Again
        u
        u

        ed 37,11
        :esc
        :run text {\"at\": [0,0], \"text\": \"abc\"}
        :run text {\"at\": [0,0], \"text\": \"abc\", \"height\": 3, \"rotation\": 90, \"justify\": \"br\"}
        :run text {\"at\": [0,0], \"text\": \"abc\", \"justify\": \"zz\"} # fails
        :run text {\"at\": [0,0]} # fails
        :run text {\"at\": [0,0], \"text\": \"abc\", \"height\": 0} # fails
        select l

        :run textedit {\"text\": \"def\"}
        :run textedit {} # fails",
    );
}

/// A comb: a long line crossed by three, an arc, a circle and a polyline, away from the rest of the page.
const COMB: &str = "line 1000,0 1100,0
        
        line 1020,-10 1020,40
        
        line 1040,-10 1040,40
        
        line 1060,-10 1060,40
        
        circle 1130,0 20
        line 1100,5 1160,5
        
        pline 1000,60 1040,60 a 1060,80 l 1060,120 1000,120 1000,60
        ";

#[test]
fn trim() {
    same(
        "trim",
        &format!(
            "{COMB}
        tr
        1030,0
        1010,0
        1130,20
        1020,30
        1020,-5
        u
        1000,20 1100,20
        1000,300 1001,301
        c 1030,-20 1070,30
        f 1000,90 1070,90
        1150,30
        1160,40
        
        :run trim {{\"fence\": [[1000,10],[1100,10]], \"mode\": \"quick\"}} # fails
        u
        tr o s
        1040,30
        
        1030,0
        1090,0
        e e
        1130,-20
        1155,5
        r 1040,30
        
        f 1000,90 1070,90
        
        1090,0
        
        tr o q
        
        select 1040,30
        
        tr 1050,0
        "
        ),
    );
}

#[test]
fn extend() {
    same(
        "extend",
        &format!(
            "{COMB}
        line 1075,-10 1075,-50
        
        line 1065,-30 1070,-30
        
        arc 1100,-40 1090,-30 1080,-40
        pline 1010,-60 1012,-50 a 1016,-46
        
        ex
        1070,-30
        1066,-30
        1082,-36
        1016,-46
        1010,-60
        1130,20
        c 1000,-100 1200,-20
        
        :run extend {{\"fence\": [[1050,-90],[1090,20]]}}
        :run extend {{\"fence\": [[1050,-90],[1090,20]], \"edgeMode\": \"extend\"}}
        :run extend {{}} # fails"
        ),
    );
}

#[test]
fn explode_and_join() {
    same(
        "explode_and_join",
        &format!(
            "{COMB}
        x 1000,90
        
        j c 990,50 1065,125
        
        x l
        
        j 1000,90 1020,60 1055,65
        
        line 1000,200 1010,200
        
        line 1030,200 1015,200
        
        line 1050,230 1030,200
        
        j 1005,200 1020,200
        
        j 1005,200 1040,215
        
        arc c 1100,200 1110,200 1100,210
        arc c 1100,200 1090,200 1100,190
        j 1107,207
        1093,193
        
        arc c 1100,200 1100,190 1100,205
        j 1107,207 1093,193
        
        n
        j
        1000,0
        y
        arc c 1200,200 1210,200 1200,210
        j l
        
        l
        pline 1300,200 w 2 4 1310,200 w 1 1 1320,210
        
        pline 1340,210 w 3 3 1330,220 1320,210
        
        line 1300,200 1290,190
        
        j 1305,200 1295,195
        
        j 1305,200 1335,215
        
        j 1000,200
        
        x all
        
        :run explode {{\"handles\": []}}
        :run join {{\"handles\": []}} # fails"
        ),
    );
}

#[test]
fn array() {
    same(
        "array",
        &format!(
            "{LINES}
        -array w 990,-10 1020,20
        
        r 2 3 20 30
        -array w 990,-10 1015,15
        
        r 2 2 1000,0
        1015,-20
        -array w 990,-10 1015,15
        
        r 1 1
        -array w 990,-10 1015,15
        
        r 1 3 -40
        -array w 990,-10 1015,15
        
        p 900,0 6 270 y
        -array w 990,-10 1015,15
        
        p b 1000,0 900,0 4 360
        n
        -array 1005,0
        
        p 900,0 4 -90
        n
        select l
        
        :run -array {{\"rows\": 2, \"cols\": 2, \"rowSpacing\": 5, \"colSpacing\": 6}}
        :run -array {{\"type\": \"polar\", \"center\": [0,0], \"count\": 3}}
        :run -array {{\"type\": \"polar\", \"center\": [0,0], \"count\": 3, \"rotate\": false, \"angle\": 90}}
        :run -array {{\"rows\": 0}} # fails, answer
        :run -array {{\"rows\": 100000, \"cols\": 10}} # fails, answer"
        ),
    );
}

#[test]
fn zoom_pan_and_the_drafting_aids() {
    same(
        "zoom_pan_and_the_drafting_aids",
        &format!(
            "{LINES}
        zoom w -20,-20 220,120
        z e
        z 0,0
        :at 30,50
        50,40
        z 2x
        z s .5x
        z c 10,10
        
        z c 20,10
        3x
        z c 20,10
        80
        z p
        z p
        line 0,0
        'z w 0,0 9,9
        '-pan 1,1 4,5
        5,5
        
        -pan 3,4
        
        :run zoom {{\"mode\": \"in\"}}
        :run zoom {{\"mode\": \"out\"}}
        :run zoom {{\"mode\": \"window\", \"p1\": [0,0], \"p2\": [5,90]}}
        :run zoom {{\"mode\": \"window\", \"p1\": [0,0]}} # fails
        :run zoom {{\"mode\": \"scale\", \"factor\": 0}} # fails, answer
        :run pan {{\"center\": [5,6]}}
        :run pan {{\"delta\": [5,6]}}
        select 1005,0
        z o
        ortho
        grid
        snap
        polar
        :run snap {{\"on\": true}}
        :run dsettings {{\"snapunit\": [2,3], \"gridunit\": [0,5], \"polarang\": 45, \"gridmajor\": 4}} # answer
        :run getvar {{\"name\": \"snapunit\"}}
        :run getvar {{\"name\": \"polarang\"}}
        :run getvar {{\"name\": \"orthomode\"}}
        :run getvar {{\"name\": \"clayer\"}}
        :run getvar {{\"name\": \"viewctr\"}}
        :run getvar {{\"name\": \"extmax\"}}
        :run getvar {{\"name\": \"nothing\"}} # fails"
        ),
    );
}

#[test]
fn what_an_agent_reads() {
    same(
        "what_an_agent_reads",
        &format!(
            "{COMB}
        pline 1200,0 1220,0 1200,20 1220,20 c
        pline 1300,0 1320,0 1320,20 1320,20 1300,0
        
        line 1400,0 1410,0 1410,10
        
        arc c 1400,0 1410,0 1400,10
        line 1500,0 1510,0
        
        arc c 1505,0 1510,0 1500,0
        arc c 1605,0 1610,0 1600,0
        arc c 1605,0 1600,0 1610,0
        :run drawing.inspect {{}}
        :run drawing.inspect {{\"entities\": false}}
        :run entities {{\"type\": \"line\", \"limit\": 5, \"offset\": 2}}
        :run entities {{\"type\": \"lwpolyline\"}}
        :run entities {{\"layer\": \"POWER\"}}
        :run entities {{\"window\": [[1000,-20],[1050,50]]}}
        :run entities {{\"window\": [[1000,-20],[1050,50]], \"crossing\": false}}
        :run entities {{\"window\": [1]}} # fails
        :run texts {{}}
        :run texts {{\"contains\": \"A\"}}
        :run texts {{\"limit\": -1}} # fails
        :run shapes {{}}
        :run shapes {{\"window\": [[1190,-20],[1350,50]]}}
        :run loops {{}}
        :run loops {{\"tolerance\": 0}} # fails
        text 1700,0 # said
        2.5
        0
        A
        
        :run usage {{\"type\": \"layers\"}}
        :run usage {{\"type\": \"linetypes\"}}
        :run usage {{\"type\": \"blocks\", \"limit\": 1, \"offset\": 1}}
        :run usage {{}} # answer
        :run usage {{\"type\": \"colours\"}} # fails, answer"
        ),
    );
}

#[test]
fn round_and_angled_corners() {
    // Each pair crosses, and is picked where it begins: a line keeps its direction.
    same(
        "round_and_angled_corners",
        &format!(
            "{COMB}
        line 1200,0 1230,0

        line 1220,-20 1220,20

        line 1300,0 1330,0

        line 1320,-20 1320,20

        line 1400,0 1430,0

        line 1420,-20 1420,20

        line 1500,0 1530,0

        line 1520,-20 1520,20

        line 1600,0 1630,0

        line 1620,-20 1620,20

        line 1700,0 1730,0

        line 1720,-20 1720,20

        arc 1800,0 1810,10 1820,0
        line 1800,30 1812,-5

        line 1900,0 1910,0

        line 1900,8 1910,8

        f r 5
        1205,0
        1220,-15
        f
        1305,0
        1320,-15
        f t n r 3
        1405,0
        1420,-15
        f t t r 0
        1505,0
        1520,-15
        f r 2
        1000,115 # band
        1005,120
        f
        1000,90 # band
        1030,120
        f
        1802,24 # band
        1802,5
        f
        1905,0
        1905,8
        f r 4 p
        1030,60
        f m
        1405,0
        1420,-15
        u

        cha d 2 3
        1605,0
        1620,-15
        cha a 4 30
        1705,0
        1720,-15
        cha p
        1060,100
        :run fillet {{\"h1\": \"zz\"}} # fails
        :run chamfer {{}} # fails
        u
        u"
        ),
    );
}

#[test]
fn offset() {
    same(
        "offset",
        &format!(
            "{COMB}
        arc 1200,0 1210,10 1200,20
        pline 1300,0 1320,0 1320,20 1340,20

        o 3
        1050,0
        1050,20
        1150,0
        1150,40
        1150,0
        1130,1
        1210,10
        1230,10
        1030,60
        1030,50
        1030,60
        1030,90
        1310,0
        1310,9
        1310,0
        1310,-9
        u

        o t
        1020,30
        1012,30
        e
        o e y l c 1002,3 1002,7
        1040,30
        m
        1050,30
        1055,30


        o -1
        abc
        2
        1130,20
        1130,0


        o 30
        1130,20
        1130,0

        :run offset {{}} # fails"
        ),
    );
}

#[test]
fn breaks() {
    same(
        "breaks",
        &format!(
            "{COMB}
        br 1010,0
        1015,0
        br 1090,0
        f 1080,0
        1070,0
        br 1150,0
        1130,20
        br 1130,60

        br 1030,60
        1060,100
        breakatpoint 1020,30
        1020,20
        breakatpoint 1040,30
        1040,40
        select 1060,30

        br
        :esc
        :run break {{}} # fails
        u"
        ),
    );
}

#[test]
fn lengthen() {
    same(
        "lengthen",
        &format!(
            "{COMB}
        arc c 1200,0 1210,0 1200,10
        pline 1300,0 1320,0 1320,20

        len
        1050,0
        1210,0
        de 5
        1010,0
        1090,0
        1320,18
        1301,0
        u

        len p 50
        1020,30
        1208,6

        len t 12
        1040,30
        1210,0

        len t a 45
        1209,1

        len de a 30
        1040,30
        1209,1

        len dy
        1060,30
        1066,55

        len p -5
        0
        :esc
        :run lengthen {{}} # fails
        u"
        ),
    );
}

#[test]
fn align_and_polygons() {
    same(
        "align_and_polygons",
        &format!(
            "{COMB}
        :run align {{\"handles\": [], \"s1\": [1020,-10], \"d1\": [1300,0]}}
        select 1020,30

        :run align {{\"s1\": [1020,-10], \"d1\": [1300,0], \"s2\": [1020,40], \"d2\": [1330,30], \"scale\": true}}
        :run align {{\"s1\": [1300,0], \"d1\": [1300,5], \"s2\": [1330,30], \"d2\": [1300,90]}}
        :esc
        al 1040,30

        1040,-10
        1400,0

        al 1060,30

        1060,-10
        1500,0
        
        pol 6 1600,0 i 10
        pol 5 1650,0 c 10
        pol

        1700,0 # prompt
        i
        1705,5
        pol 2
        1500
        3 e 1800,0 1810,3
        :run polygon {{\"center\": [1900,0], \"radius\": 5, \"sides\": 8, \"inscribed\": false, \"angle\": 10}}
        :run polygon {{\"center\": [1900,0], \"radius\": 5}}
        :run polygon {{\"sides\": 3, \"edge\": [[1900,0],[1900,0]]}} # fails
        :run polygon {{\"sides\": 2, \"center\": [0,0], \"radius\": 1}} # fails
        :run align {{}} # fails"
        ),
    );
}

#[test]
fn divide_and_pedit() {
    same(
        "divide_and_pedit",
        &format!(
            "{COMB}
        div 1050,0
        4
        div 1130,20
        6
        div 1030,60
        1 # said
        5
        line 1300,0 1310,0

        line 1310,0 1310,10

        arc c 1310,20 1310,10 1320,20
        pe 1305,0

        j 1310,5 1313,11

        c # said, undo
        o
        u
        u

        pe 1030,60
        c
        o

        pe 1130,20
        1150,3
        n
        :run divide {{}} # fails
        :run pedit {{}} # fails"
        ),
    );
}

#[test]
fn matching_and_finding() {
    same(
        "matching_and_finding",
        &format!(
            "{COMB}
        ma 1030,60
        1130,20
        1040,30

        select 1040,30

        :run selectsimilar {{}} # answer
        :esc
        selectsimilar 1130,20

        :esc
        :run selectsimilar {{}} # fails
        :run matchprop {{}} # fails
        :run find {{\"find\": \"a\"}} # answer
        :run find {{\"find\": \"A\", \"matchCase\": true}} # answer
        :run find {{\"find\": \"a\", \"wholeWord\": true}} # answer
        :run find {{\"find\": \"a\", \"replace\": \"xy\"}} # answer
        :run find {{}} # fails"
        ),
    );
}

#[test]
fn distances_and_areas() {
    same(
        "distances_and_areas",
        &format!(
            "{COMB}
        di 1000,0 1010,5

        di 1000,0 m 1010,0
        1010,10
        u
        1020,0
        t

        line 0,0
        'di 1,1 4,5

        9,9

        aa 1000,0 1010,0 1010,10
        u
        1020,20


        aa

        1130,20

        aa a 1000,0 1010,0 1010,10

        s o 1130,20

        1000,0 1001,0

        :run dist {{\"p1\": [1,2], \"p2\": [4,6]}} # answer
        :run area {{\"points\": [[0,0],[10,0],[10,5]]}}
        :run dist {{\"p1\": [0,0]}} # fails
        line 1500,0 1510,0

        line 1520,0 1530,0

        u
        u
        :run mredo {{\"count\": 2}} # answer
        u
        u
        :run mredo {{\"all\": true}} # answer"
        ),
    );
}

#[test]
fn a_corner_too_large_for_its_lines_is_refused() {
    crate::session::add_faulty();
    let mut s = Session::empty();
    s.new_drawing();
    let mut line = |points: Value| s.execute("line", &json!({ "points": points })).unwrap()["handles"][0].clone();
    let (h1, h2) = (line(json!([[0, 0], [30, 0]])), line(json!([[30, 0], [30, 40]])));
    let corner = json!({ "h1": h1, "p1": [5, 0], "h2": h2, "p2": [30, 35] });
    let with = |more: Value| {
        let mut all = corner.clone();
        all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        all
    };
    let before = s.doc().unwrap().model.clone();
    assert!(s.execute("fillet", &with(json!({ "radius": 500 }))).is_err());
    assert!(s.execute("chamfer", &with(json!({ "d1": 5, "d2": 1000 }))).is_err());
    assert!(before.iter().eq(s.doc().unwrap().model.iter()));
    s.execute("fillet", &with(json!({ "radius": 5 }))).unwrap();
    assert_eq!(s.doc().unwrap().model.len(), 3);
}

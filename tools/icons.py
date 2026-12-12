"""Build src/icons.txt from hand-drawn parts. '#' ink, '.' paper (knocks out what is
behind it), ' ' clear. Run: python3 tools/icons.py src/icons.txt"""
import sys

N = 24

CLOUD = [  # 22 x 12, the one cloud every icon uses
    "         ####         ",
    "       ##....##       ",
    "      #........#      ",
    "     #..........#     ",
    "  ####..........####  ",
    " #..................# ",
    "#....................#",
    "#....................#",
    "#....................#",
    "#....................#",
    " #..................# ",
    "  ##################  ",
]

SUN = [  # 17 x 17
    "        #        ",
    "        #        ",
    "  #     #     #  ",
    "   #         #   ",
    "      #####      ",
    "     #######     ",
    "    #########    ",
    "    #########    ",
    "###.#########.###",
    "    #########    ",
    "    #########    ",
    "     #######     ",
    "      #####      ",
    "   #         #   ",
    "  #     #     #  ",
    "        #        ",
    "        #        ",
]

SMALL_SUN = [  # 13 x 13
    "      #      ",
    "      #      ",
    " #         # ",
    "  #  ###  #  ",
    "    #####    ",
    "   #######   ",
    "## ####### ##",
    "   #######   ",
    "    #####    ",
    "  #  ###  #  ",
    " #         # ",
    "      #      ",
    "      #      ",
]

MOON = [  # 17 x 17, a crescent opening to the upper right
    "      ##         ",
    "    ###          ",
    "   ####          ",
    "  ####           ",
    " #####           ",
    " #####           ",
    "######           ",
    "######           ",
    "#######          ",
    "#######          ",
    "########         ",
    " ########        ",
    " ##########      ",
    "  #############  ",
    "   ###########   ",
    "    #########    ",
    "      #####      ",
]

SMALL_MOON = [  # 11 x 11
    "    #      ",
    "  ###      ",
    " ###       ",
    " ###       ",
    "####       ",
    "#####      ",
    "#####      ",
    " #####     ",
    " ######### ",
    "  #######  ",
    "    ###    ",
]

BOLT = [  # 7 x 10
    "   ####",
    "  #### ",
    "  ###  ",
    " ######",
    "#######",
    "   ### ",
    "  ###  ",
    "  ##   ",
    " ##    ",
    " #     ",
]

FLAKE = [  # 7 x 7
    "#  #  #",
    " # # # ",
    "  ###  ",
    "#######",
    "  ###  ",
    " # # # ",
    "#  #  #",
]

HAIL = [  # 4 x 4
    " ## ",
    "#..#",
    "#..#",
    " ## ",
]

GUST_HIGH = [  # 18 x 6
    "             ###  ",
    "            #   # ",
    "                # ",
    "               #  ",
    "###############   ",
    "                  ",
]

GUST_LOW = [  # 22 x 6
    "######################",
    "                     #",
    "                     #",
    "                   ## ",
    "                ###   ",
    "                      ",
]


def blank():
    return [[" "] * N for _ in range(N)]


def stamp(g, part, x0, y0):
    for y, row in enumerate(part):
        for x, c in enumerate(row):
            if c != " " and 0 <= y0 + y < N and 0 <= x0 + x < N:
                g[y0 + y][x0 + x] = c


def drop(g, x, y, length):
    """A raindrop: a 45-degree stroke, falling to the left."""
    for i in range(length):
        g[y + i][x - i] = "#"


ICONS = {}


def icon(name, *parts):
    g = blank()
    for p in parts:
        p(g)
    ICONS[name] = g


S = lambda part, x, y: (lambda g: stamp(g, part, x, y))
D = lambda x, y, n: (lambda g: drop(g, x, y, n))

icon("sunny", S(SUN, 3, 3))
icon("clear-night", S(MOON, 4, 3))
icon("partlycloudy", S(SMALL_SUN, 10, 0), S(CLOUD, 1, 10))
icon("partlycloudy-night", S(SMALL_MOON, 11, 0), S(CLOUD, 1, 10))
icon("cloudy", S(CLOUD, 1, 6))
icon("rainy", S(CLOUD, 1, 2), D(8, 16, 3), D(13, 17, 3), D(18, 16, 3))
icon("pouring", S(CLOUD, 1, 2), D(6, 16, 5), D(10, 16, 5), D(14, 16, 5), D(18, 16, 5))
icon("lightning", S(CLOUD, 1, 2), S(BOLT, 9, 13))
icon("lightning-rainy", S(CLOUD, 1, 2), S(BOLT, 9, 13), D(6, 16, 3), D(20, 16, 3))
icon("snowy", S(CLOUD, 1, 2), S(FLAKE, 4, 16), S(FLAKE, 13, 16))
icon("snowy-rainy", S(CLOUD, 1, 2), D(7, 16, 4), S(FLAKE, 9, 16), D(21, 16, 4))
icon("hail", S(CLOUD, 1, 2), S(HAIL, 5, 17), S(HAIL, 10, 19), S(HAIL, 15, 17))
icon("fog", lambda g: [stamp(g, ["#" * n], x, y) for x, y, n in ((3, 6, 18), (1, 10, 16), (5, 14, 18), (2, 18, 15))])
icon("windy", S(GUST_HIGH, 2, 5), S(GUST_LOW, 0, 13))
icon("windy-variant", S(CLOUD, 1, 1), S(GUST_LOW, 0, 15))

with open(sys.argv[1], "w") as f:
    f.write("# Weather icons, 24 x 24, shown at 2x. '#' ink, '.' paper, ' ' clear.\n")
    f.write("# Built from the parts in tools/icons.py; edit there and rebuild.\n\n")
    for name, g in ICONS.items():
        f.write(f"[{name}]\n")
        for row in g:
            f.write("".join(row).rstrip() + "\n")
        f.write("\n")
print("wrote", len(ICONS))

"""Crea i file del titolo: la schermata 05_001_Title_Logo.gfx coi nostri strati, 05_000_Title.gfx con la versione della mod e gli elenchi delle immagini 01_common_h/l.sblytbnd.dcx.
uso: crea_intro.py cartella_originali cartella_uscita
Negli originali, presi dagli archivi del gioco: 05_000_title.gfx, 05_001_title_logo.gfx, 01_common_h.sblytbnd.dcx, 01_common_l.sblytbnd.dcx.
Serve NR=cartella con nr.py (apre i dcx con la libreria Oodle del gioco). Le immagini vere stanno in intro.bin, fatto dalla pagina
"Prova intro.html": la mod (titolo.rs) le mette nel foglio SB_Provisional_0, dove il gioco tiene solo il suo logo."""
import os, re, struct, sys
sys.path.insert(0, os.environ.get('NR', '.')); import nr
da, a = sys.argv[1:3]; os.makedirs(a, exist_ok=True)
# posto di ogni immagine nel foglio 4096x1024, come POSTI nella pagina: x, y, larghezza, altezza
POSTI = dict(muro=(0, 0, 1344, 756), inciso=(1348, 0, 1324, 780), incisog=(2676, 0, 992, 304), runa=(2676, 308, 768, 680), vena=(4020, 0, 32, 32),
             anello=(3624, 592, 232, 232), grana=(3676, 4, 256, 256), alone=(3860, 592, 212, 120), scrittan=(0, 784, 1524, 196), scrittaga=(1532, 784, 1136, 196),
             scrittagb=(3628, 828, 388, 196), nebbia=(3864, 716, 212, 108), scintilla=(3940, 0, 32, 32), sasso=(3980, 0, 16, 16))
# la stessa immagine con una tinta, rosso verde blu su 256: il muro nel foglio e' schiarito, qui torna com'era o diventa grigio; la runa a riposo e' brace scura
TINTE = dict(muroc=('muro', (190, 190, 190)), murog=('muro', (172, 194, 246)), runac=('runa', (120, 120, 120)))
# strati dal fondo in su, come STRATI in titolo.rs: nome, immagine, si somma alla luce sotto?
STRATI = [('Muro', 'muroc', 0), ('Inciso', 'inciso', 0), ('MuroG', 'murog', 0), ('IncisoG', 'incisog', 0), ('Grana', 'grana', 0),
          ('NebA0', 'nebbia', 0), ('NebA1', 'nebbia', 0), ('NebA2', 'nebbia', 0), ('Alone', 'alone', 1), ('Runa', 'runac', 0), ('RunaL', 'runa', 1)]
STRATI += [(f'V{i}', 'vena', 1) for i in range(520)]        # l'impulso che scorre nella runa e nelle crepe
STRATI += [('Scritta', 'scrittan', 0), ('ScrittaG', 'scrittag', 0), ('Anello', 'anello', 1)]
STRATI += [(f'S{i}', 'scintilla', 1) for i in range(64)] + [(f'P{i}', 'sasso', 0) for i in range(24)]
STRATI += [('NebB0', 'nebbia', 0), ('NebB1', 'nebbia', 0), ('NebB2', 'nebbia', 0)]
STRATI += [('Velo', 'nero', 0)]      # nero, acceso da subito e gia' in mezzo allo schermo: lo copre tutto finche' le nostre immagini non ci sono

class Bit:
    def __init__(s): s.v = []
    def u(s, x, n): s.v += [(x >> (n - 1 - i)) & 1 for i in range(n)]; return s
    def i(s, x, n): return s.u(x & ((1 << n) - 1), n)
    def fine(s):
        v = s.v + [0] * (-len(s.v) % 8); return bytes(int(''.join(map(str, v[i:i + 8])), 2) for i in range(0, len(v), 8))
def larg(*x): return max((abs(v) if v >= 0 else abs(v) - 1).bit_length() for v in x) + 1
def matrice(x, y, s=None, coricata=False):
    b = Bit()
    if coricata:       # un quarto di giro indietro: la runa nel foglio e' coricata
        b.u(1, 1).u(2, 5).i(0, 2).i(0, 2).u(1, 1).u(18, 5).i(-65536, 18).i(65536, 18); v = [round(x * 20), round(y * 20)]; n = larg(*v); return b.u(n, 5).i(v[0], n).i(v[1], n).fine()
    if s is None: b.u(0, 1)
    else: v = round(s * 65536); n = larg(v); b.u(1, 1).u(n, 5).i(v, n).i(v, n)
    b.u(0, 1); v = [round(x * 20), round(y * 20)]; n = larg(*v); return b.u(n, 5).i(v[0], n).i(v[1], n).fine()
def colori(alfa, rgb=(256, 256, 256)): return Bit().u(1, 2).u(10, 4).i(rgb[0], 10).i(rgb[1], 10).i(rgb[2], 10).i(alfa, 10).fine()
def tag(c, d, lungo=False):
    l = len(d) >= 63 or lungo; return struct.pack('<H', c << 6 | (63 if l else len(d))) + (struct.pack('<I', len(d)) if l else b'') + d
def sprite(i, corpo): return tag(39, struct.pack('<HH', i, 1) + corpo + tag(1, b'') + tag(0, b''), True)
def immagine(i, nome, w, h): return tag(1009, struct.pack('<HHHHH', i, 0, 13, w, h) + bytes([len(nome)]) + nome.encode() + bytes([len(nome) + 4]) + nome.encode() + b'.tga', True)
def rettangolo(i, x, y):
    """una forma nera larga 2x e alta 2y, col centro nell'origine"""
    x, y = round(x * 20), round(y * 20); n = larg(x, y, -x, -y)
    b = Bit().u(n, 5).i(-x, n).i(x, n).i(-y, n).i(y, n).fine() + b'\x01\0\0\0\0\0'      # un riempimento pieno, nessuna riga
    m = larg(2 * x, 2 * y); f = Bit().u(1, 4).u(0, 4).u(0, 1).u(0b00101, 5).u(n, 5).i(-x, n).i(-y, n).u(1, 1)
    for verticale, v in ((0, 2 * x), (1, 2 * y), (0, -2 * x), (1, -2 * y)): f.u(0b11, 2).u(m - 2, 4).u(0, 1).u(verticale, 1).i(v, m)
    return tag(2, struct.pack('<H', i) + b + f.u(0, 6).fine(), True)
def posa_img(prof, char, m, rgb=None): return tag(70, bytes([2 | 4 | (8 if rgb else 0), 16]) + struct.pack('<HH', prof, char) + m + (colori(256, rgb) if rgb else b''))
def posa(prof, char, nome, somma=0, alfa=0, x=0, y=0):
    """uno strato col suo nome, trasparente finche' la mod non lo accende; `somma`: fusione "aggiungi" """
    return tag(70, bytes([2 | 4 | 8 | 32, 2 if somma else 0]) + struct.pack('<HH', prof, char) + matrice(x, y) + colori(alfa) + nome.encode() + b'\0' + (b'\x08' if somma else b''))

def leggi(nome): b = open(f'{da}/{nome}', 'rb').read(); return b, 8 + (5 + 4 * (b[8] >> 3) + 7) // 8 + 4
def etichette(b, p, fine):
    while p < fine:
        i0 = p; h, = struct.unpack_from('<H', b, p); p += 2; c, l = h >> 6, h & 63
        if l == 63: l, = struct.unpack_from('<I', b, p); p += 4
        d = b[p:p + l]; p += l; yield c, d, b[i0:p]
def scrivi(nome, b, q, out): g = b[:q] + b''.join(out); g = g[:4] + struct.pack('<I', len(g)) + g[8:]; open(f'{a}/{nome}', 'wb').write(g); return g

# la versione della mod, sopra quelle del gioco. Il numero lo riscrive la mod (titolo.rs)
versione = next(r.split('"')[1] for r in open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../installatore/Cargo.toml'), encoding='utf-8') if r.startswith('version'))
b, q = leggi('05_000_title.gfx'); out, fatto = [], 0
for c, d, intero in etichette(b, q, len(b)):
    i = struct.unpack_from('<H', d)[0] if c in (37, 39) else 0
    if (c, i) == (37, 58): riga = d; assert d.endswith(b'ONLINEEE\0') and d[11:13] == b'\xec\xa1' and d[25:31] == b'\x40\x01\xff\xff\xff\xff'
    if (c, i) == (39, 51):        # via le due sfumature nere sopra e sotto il menu: sulla pietra si vedono. L'elenco ha gia' la sua maschera
        dentro = list(etichette(d, 4, len(d))); tenuti = [t for c2, d2, t in dentro if d2 != b'\x06\x06\x00\x2e\x00\x00']; assert len(tenuti) == len(dentro) - 1
        out.append(tag(39, d[:4] + b''.join(tenuti), True)); continue
    if (c, i) == (39, 62):
        # sopra le righe del gioco, piu' grande (24 punti invece di 16) e dorata
        posto = Bit().u(15, 5).i(-40, 15).i(467 * 20, 15).i(-40, 15).i(36 * 20, 15).fine()
        out.append(tag(37, struct.pack('<H', 900) + posto + riga[11:25] + struct.pack('<H', 24 * 20) + b'\xf0\xd2\x96\xff' + riga[31:-9] + f'Colourfull Ascension Ver. {versione}'.encode() + b'\0', True))
        corpo, messa = [], 0
        for c2, _, intero2 in etichette(d, 4, len(d)):
            if c2 == 1 and not messa: corpo.append(tag(26, bytes([2 | 4 | 32]) + struct.pack('<HH', 5, 900) + matrice(-232, -46) + b'ModVersion\0')); messa = 1
            corpo.append(intero2)
        out.append(tag(39, d[:4] + b''.join(corpo), True)); fatto += messa
    else: out.append(intero)
assert fatto == 1, 'versioni non trovate'
scrivi('05_000_title.gfx', b, q, out)

b, q = leggi('05_001_title_logo.gfx'); out, fatto, quadro = [], 0, 0
for c, d, intero in etichette(b, q, len(b)):
    quadro += c == 1
    # il gioco fa entrare il logo in dissolvenza in due secondi, col titolo vecchio sotto: il nostro c'e' tutto dal primo fotogramma
    if c == 26 and quadro < 60 and struct.unpack_from('<H', d, 1)[0] == 5: continue
    # il filmato del gioco resta al suo posto ma sempre trasparente: nella dissolvenza d'uscita si vedeva sotto al nostro
    if c == 26 and struct.unpack_from('<H', d, 1)[0] == 3:
        if d[0] & 2: assert d.endswith(b'Movie\0'); film = struct.unpack_from('<H', d, 3)[0]; out.append(tag(26, bytes([2 | 4 | 8 | 32]) + struct.pack('<HH', 3, film) + matrice(0, 0) + colori(0) + b'Movie\0')); fatto += 1
        continue
    if c == 70 and struct.unpack_from('<HH', d, 2) == (5, 1):        # il logo del gioco: al suo posto il contenitore coi nostri strati
        ids = {}; n = 100
        for nome, (_, _, w, h_) in POSTI.items():
            out.append(immagine(n, 'MENU_Intro_' + nome, w, h_)); ids['_' + nome] = n
            if nome == 'runa': corpo = posa_img(1, n, matrice(-h_ / 2, w / 2, coricata=True))
            # la grana copre lo schermo a piastrelle, un punto per ogni punto di uno schermo 2560x1440
            elif nome == 'grana': corpo = b''.join(posa_img(1 + i + 12 * j, n, matrice((i - 6) * 192, (j - 3.5) * 192, .75)) for j in range(7) for i in range(12))
            else: corpo = posa_img(1, n, matrice(-w / 2, -h_ / 2))
            out.append(sprite(n + 1, corpo)); ids[nome] = n + 1; n += 2     # perno al centro
        # la scritta grigia nel foglio e' in due pezzi
        out.append(sprite(n, posa_img(1, ids['_scrittaga'], matrice(-762, -98)) + posa_img(2, ids['_scrittagb'], matrice(374, -98)))); ids['scrittag'] = n; n += 1
        for nome, (img, rgb) in TINTE.items():
            w, h_ = POSTI[img][2:]; out.append(sprite(n, posa_img(1, ids['_' + img], matrice(-h_ / 2, w / 2, coricata=True) if img == 'runa' else matrice(-w / 2, -h_ / 2), rgb))); ids[nome] = n; n += 1
        out.append(rettangolo(n, 1000, 580)); out.append(sprite(n + 1, tag(26, bytes([2 | 4]) + struct.pack('<HH', 1, n) + matrice(0, 0)))); ids['nero'] = n + 1; n += 2
        out.append(sprite(n, posa_img(1, 1, d[6:])))                 # il logo di prima, se i nostri non arrivano
        corpo = posa(1, n, 'Logo', alfa=256) + b''.join(posa(2 + k, ids[img], nome, s, *((256, 960, 540) if nome == 'Velo' else ())) for k, (nome, img, s) in enumerate(STRATI))
        out.append(sprite(n + 1, corpo)); out.append(tag(26, bytes([2 | 4 | 32]) + struct.pack('<HH', 5, n + 1) + matrice(0, 0) + b'Intro\0')); fatto += 1
    else: out.append(intero)
assert fatto == 2, 'logo o filmato non trovato'
g = scrivi('05_001_title_logo.gfx', b, q, out)
for v, k in (('h', 1), ('l', 2)):
    f = f'01_common_{v}.sblytbnd.dcx'; x, capo = nr.undcx(open(f'{da}/{f}', 'rb').read()); voci = nr.bnd(x); n = 0
    for e in voci:
        if b'MENU_TitleScene.png' in e['data']:
            # il logo resta dov'e': si vede solo se le nostre immagini non sono arrivate
            righe = ''.join(f'\t<SubTexture name="MENU_Intro_{m}.png" x="{X // k}" width="{w // k}" y="{Y // k}" height="{H // k}" originalWidth="{w}" originalHeight="{H}" half="{k - 1}"/>\r\n' for m, (X, Y, w, H) in POSTI.items())
            e['data'] = e['data'].replace(b'</TextureAtlas>', righe.encode() + b'</TextureAtlas>'); n += 1
        if b'name="MENU_ItemIcon_09000.png"' in e['data']:
            # i due ritratti della skin del drago, in posti vuoti: le immagini ce le mette la mod (nuove.rs)
            for nome, X, Y, W, H in ((b'09007', 2568, 2824, 160, 160), (b'09008', 2960, 2216, 420, 220)):
                posti = [[int(re.search(rb' ' + q + rb'="(\d+)"', m[0])[1]) for q in (b'x', b'y', b'width', b'height')] for m in re.finditer(rb'<SubTexture [^>]*>', e['data'])]
                assert nome not in e['data'] and not any(x < X + W + 2 and x + w > X - 2 and y < Y + H + 2 and y + h_ > Y - 2 for x, y, w, h_ in posti)
                e['data'] = e['data'].replace(b'</TextureAtlas>', f'\t<SubTexture name="MENU_ItemIcon_{nome.decode()}.png" x="{X}" width="{W}" y="{Y}" height="{H}" originalWidth="{W}" originalHeight="{H}" half="0"/>\r\n'.encode() + b'</TextureAtlas>')
            n += 1
    assert n == 2, f
    y = nr.rebnd(x, {e['id']: e['data'] for e in voci}); assert [(e['name'], e['data']) for e in nr.bnd(y)] == [(e['name'], e['data']) for e in voci]
    open(f'{a}/{f}', 'wb').write(nr.dcx(y, capo)); print(f, len(x), '->', len(y))
print('05_001_title_logo.gfx', len(b), '->', len(g), 'strati', len(STRATI))

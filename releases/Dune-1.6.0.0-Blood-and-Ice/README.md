# Dune: Awakening 1.6.0.0 – Blood and Ice

**Frissítés napja:** 2026. december 1.

A Funcom 1.6.0.0 kiadása új térképet, feladatokat, hidegmechanikát, kriogén állapothatást, gyártóeszközöket, eseményfelületet és boltot ad a játékhoz.

## GamesTech állapot

- A GitHub-oldal nyilvántartja az 1.6.0.0 frissítést.
- **A Dune V1.5R2 magyarítás 1.6.0.0 alatti kompatibilitása nincs igazolva.**
- A [latest.json](../../latest.json) továbbra is csak a ténylegesen publikált, SHA-256-tal ellenőrzött korábbi HUB-ot jelöli aktuálisnak.
- A [terminológiai tervezet](../../localization/dune-awakening/1.6.0.0/terminologia_hu_tervezet.csv) 34 új kifejezés fordítási javaslatát tartalmazza; ez **nem teljes lokalizációs csomag**.

## Friss Dune telepítés auditja

A vizsgálat csak olvas; nem módosítja a PAK/UTOC/UCAS fájlokat, a mentéseket vagy a HUB-ot. Az eredmény a Letöltések/Downloads mappába kerül.

**Bazzite/Linux:**

```bash
curl -fLsS https://raw.githubusercontent.com/hutoczky/GamesTech-Professional-HU/main/scripts/gamestech_dune_160_audit_bazzite.sh -o /tmp/gamestech_dune_160_audit_bazzite.sh
bash -n /tmp/gamestech_dune_160_audit_bazzite.sh
bash /tmp/gamestech_dune_160_audit_bazzite.sh
rm -f -- /tmp/gamestech_dune_160_audit_bazzite.sh
```

**Windows PowerShell:**

```powershell
Invoke-WebRequest -UseBasicParsing -Uri "https://raw.githubusercontent.com/hutoczky/GamesTech-Professional-HU/main/scripts/gamestech_dune_160_audit_windows.ps1" -OutFile "$env:TEMP\gamestech_dune_160_audit_windows.ps1"
powershell -NoProfile -File "$env:TEMP\gamestech_dune_160_audit_windows.ps1"
```

Ha Windows házirend blokkolja a szkriptet, a felhasználó maga engedélyezheti a helyi futtatást.

## Mit kell még elvégezni?

1. A telepített 1.6.0.0 új angol lokalizációs állományainak szabályos exportja, szükség esetén a friss `Localization.pak` feloldása.
2. A korábbi magyar fordítás és az új `namespace/key` rekordok összevetése.
3. Az új és módosult szövegek kontextushelyes fordítása, ékezet- és helyőrző-ellenőrzés.
4. A Windows/Bazzite PAK/IoStore telepítési és visszaállítási tesztek, játékbeli magyar megjelenés ellenőrzése.
5. Új, teljes HUB ZIP létrehozása és ellenőrzött GitHub Release feltöltése; csak ezután lehet `latest.json` verziót váltani.

**Hivatalos forrás:** https://duneawakening.com/news/dune-awakening-blood-and-ice-expansion-patch-notes/

[GitHub hibajegy és állapotkövetés](https://github.com/hutoczky/GamesTech-Professional-HU/issues/1)

# 0707TV

Program na PC (Windows / Linux / macOS) do sterowania telewizorem **Philips z Saphi OS**
przez sieć, z pilotem na ekranie, Ambilight i obsługą zewnętrznego dekodera (np. Orange).

Repozytorium: **0707_pylips_saphios** · Program: **0707TV** · Wersja: patrz [CHANGELOG.md](CHANGELOG.md)

Oparte na pomyśle i liście komend projektu [pylips](https://github.com/eslavnov/pylips)
(JointSpace API Philipsa), napisane od nowa w Rust z interfejsem graficznym (egui).

## Co potrafi

- **Pilot:** zasilanie, źródło, Home, opcje, kursory + OK, głośność, kanały, media, kolory, cyfry.
- **Pasek głośności** po prawej na każdej zakładce (aktualny poziom, suwak, +/−, wyciszenie).
- **Dekoder:** własna lista kanałów (nazwa + numer), kanał góra/dół, mini-pilot. Działa przez
  HDMI-CEC (EasyLink), czyli telewizor przekazuje klawisze do dekodera.
- **Ambilight:** włącz/wyłącz, kolory, za obrazem, za dźwiękiem, własny kolor, diagnostyka.
- **Kanały i źródła:** lista kanałów telewizora z wyszukiwarką, przełączanie wejść HDMI.
- **Status:** zasilanie, głośność, aktualny kanał (odświeżane automatycznie).
- **Zaawansowane:** konfiguracja HDMI, połączenia, komendy po nazwie, własne zapytania GET/POST.

## Wymagania

- Telewizor Philips z Saphi OS w tej samej sieci co komputer (API na `http://IP:1925`).
- Do zbudowania ze źródeł: [Rust](https://rustup.rs). Na Windowsie dodatkowo
  **Build Tools for Visual Studio** z pakietem „Programowanie klasycznych aplikacji w języku C++”.

## Budowanie

### Windows
1. Zainstaluj Rust (`rustup-init.exe` z https://rustup.rs).
2. Zainstaluj Build Tools:
   ```
   winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
   ```
3. Dwukrotnie kliknij `build-windows.bat`. Powstanie `0707TV.exe`.

### Bez instalowania czegokolwiek (GitHub Actions)
Po wrzuceniu repozytorium na GitHuba: zakładka **Actions → Windows build → Run workflow**.
Gotowy `0707TV.exe` pobierzesz z artefaktów. Po wypchnięciu tagu `v1.0.0` plik trafi
automatycznie do **Releases**.

### Linux / macOS
```
cargo run --release
```

## Pierwsze uruchomienie

1. Wpisz adres IP telewizora (np. `192.168.1.25`) i kliknij **Wykryj**.
   Powinien pojawić się komunikat „Ten telewizor nie wymaga parowania”.
2. Wejdź w **Zaawansowane → Wejścia HDMI**, wpisz nazwy urządzeń i zaznacz, które wejście
   to dekoder (np. HDMI 3).
3. W zakładce **Dekoder** kliknij **Edytuj listę** i wpisz swoje kanały z numerami jak w dekoderze.
4. Włącz **EasyLink / HDMI-CEC** w telewizorze i w dekoderze.

Ustawienia zapisują się obok programu w `settings.json` i `decoder.json`.

## Przełączanie źródła (HDMI)

Saphi OS odpowiada na zmianę źródła przez API błędem „method not allowed”, dlatego 0707TV
przełącza wejście tak jak pilot: **Źródło → strzałki w górę (na początek listy) → strzałki w dół → OK**.

W **Zaawansowane → Wejścia HDMI** są dwie liczby do dopasowania:
- „Pozycji na liście źródeł przed HDMI 1” (domyślnie 1, np. wpis „TV”),
- „Strzałek w górę po otwarciu listy” (domyślnie 8).

Jeśli program ląduje na złym wejściu, zmień pierwszą liczbę o 1 w górę lub w dół.

## Ambilight nie reaguje?

1. Spróbuj przycisku **Przełącz (klawisz)** w zakładce Ambilight (wysyła klawisz jak pilot).
2. Kliknij **Sprawdź API Ambilight** i sprawdź w logu odpowiedzi telewizora.
3. Wypróbuj przełączniki **Tryb: internal / manual / expert**.
4. Wklej wynik z logu do zgłoszenia (Issue) w repozytorium.

## Dekoder (Orange Multistream 4K i podobne)

Telewizor nie widzi listy kanałów dekodera, więc lista jest Twoja (plik `decoder.json`).
Kliknięcie kanału przełącza telewizor na wejście dekodera i wysyła numer cyframi.
Przyciski Kanał góra/dół wysyłają klawisze kanałów; jeśli dekoder ich nie rozumie, zaznacz w zakładce Dekoder
(Ustawienia dekodera) opcję użycia klawiszy Następny/Poprzedni.

## Dodanie projektu na GitHuba (krok po kroku)

1. Zaloguj się na https://github.com i kliknij **New repository**.
2. Nazwa: `0707_pylips_saphios`, widoczność dowolna. **Nie** zaznaczaj opcji dodawania README.
3. Na komputerze w folderze projektu:
   ```
   git init
   git add .
   git commit -m "0707TV 1.0.0"
   git branch -M main
   git remote add origin https://github.com/TWOJ_LOGIN/0707_pylips_saphios.git
   git push -u origin main
   ```
4. Zakładka **Actions → Windows build → Run workflow** zbuduje `0707TV.exe`.
5. Wydanie z plikiem .exe:
   ```
   git tag v1.0.0
   git push origin v1.0.0
   ```
   Plik pojawi się w **Releases**.

Pliki `settings.json` i `decoder.json` są w `.gitignore`, więc Twoje adresy IP i listy kanałów
nie trafią do repozytorium.

## Struktura

```
src/main.rs            interfejs (egui)
src/api.rs             klient API telewizora (HTTP, digest, parowanie)
available_commands.json lista komend (jak w pylips)
build-windows.bat      budowanie na Windowsie
.github/workflows/     automatyczne budowanie .exe
```

## Uwaga

Projekt nie jest powiązany z firmą Philips ani Orange. Używasz go na własną odpowiedzialność.

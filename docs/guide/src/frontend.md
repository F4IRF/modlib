# Extraire un canal d’un enregistrement IQ

L’[exemple complet](../../../modlib/examples/frontend.rs) sélectionne un canal situé
24 kHz au-dessus du centre de la capture. Il lit des paires I puis Q en entiers
signés de 16 bits à 192 kéch/s et écrit des paires de flottants de 32 bits à
32 kéch/s. Les deux flux sont bruts, en petit-boutiste, sans en-tête.

Depuis la racine du dépôt, avec une capture au bon format, exécuter

```sh
cargo run --release -p modlib --features io --example frontend < capture.cs16 > canal.cf32
```

Un signal à +25 kHz dans la capture doit apparaître à +1 kHz dans la sortie.
Le résultat reste un signal IQ. La démodulation audio relève de la couche 2.

## Adapter la chaîne à une capture

| Bloc | Réglage de l’exemple | Effet |
|---|---|---|
| `IqFormat::Cs16(Endian::Little)` | 4 octets par paire | Divise chaque composante par 32 768. |
| `DcBlocker` | 50 Hz | Réduit le pic continu avant de déplacer le canal. |
| `Mixer` | +24 000 Hz | Soustrait 24 kHz à chaque fréquence. |
| `FirDecimator` | 193 coefficients, coupure à 12 kHz, facteur 4 | Limite la bande et passe de 192 à 48 kéch/s. |
| `Resampler` | 2/3 | Passe de 48 à 32 kéch/s. |
| `Agc` | cible 0,5, attaque 1 ms, relâchement 10 ms | Stabilise l’enveloppe, avec un gain maximal de 20. |

Pour changer de cadence, recalculer la coupure du FIR en cycles par échantillon
avec `coupure_hz / cadence_entrée_hz`. La bande de transition doit laisser
assez de place pour rejeter les fréquences qui se replieraient après décimation.
`Resampler::new(L, M)` multiplie la cadence par L/M. Les rapports admis vont
de 1/256 à 256. Pour un rapport non entier sans fraction connue, utiliser
`Resampler::fractional`.

Conserver les blocs entre les lectures. `Block::process` consomme la tranche
entière et ajoute ses sorties au vecteur fourni. Vider les vecteurs temporaires
avec `clear()` avant de les réutiliser. `reset()` démarre une nouvelle capture
et efface l’historique des filtres. À la fin du fichier, `IqDecoder::finish()`
signale une paire incomplète. Les filtres causaux ne prolongent pas le fichier
automatiquement. Ajouter des zéros en entrée si la fin de la réponse impulsionnelle
est utile.

## Vérifier le résultat

Le test `raw_iq_to_32_khz_rejects_stronger_alias` compare le signal filtré
à une sinusoïde de référence avant contrôle de gain. Il compense les retards
du FIR (96 échantillons à 192 kéch/s) et du rééchantillonneur (60 à 48 kéch/s).
Le test de l’exemple ajoute le décalage continu et vérifie aussi le gain final.

```sh
cargo test -p modlib --features io --test frontend --example frontend
cargo test --workspace --locked --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo doc -p modlib --all-features --no-deps
```

L’option `io` active la conversion des octets. L’option `fft` ajoute `Fft`,
`Spectrum` et `Channelizer`. Les autres blocs DSP sont disponibles sans option.
La bibliothèque déclare Rust 1.85. Pour les tests, la version de `proptest`
verrouillée dans ce dépôt demande Rust 1.88 ou plus récent.

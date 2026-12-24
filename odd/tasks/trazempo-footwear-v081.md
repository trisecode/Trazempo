# Trazempo v0.8.1 · Calzado flexible
Base c1b67caa3223bd647ac9f103627b5bf40a341d41 · trazempo-v081 v2 · Run all

## Specs
S1. “Guardar primeros planos de ambos pies de Pip, Vela y Oro al caminar, correr, frenar y agacharse. Marcar talón, tobillo, base de los dedos y punta.”
S2. “Probar primero con la bota alta de Vela. La abertura sigue la espinilla, el empeine se pliega y la suela conserva el apoyo. Comparar antes y después sin efectos.”
S3. “Flexionar la suela en la base de los dedos durante el despegue. Mantener el contacto previsto sin deslizar ni hundir la puntera. No agregar flexión cuando todo el pie está apoyado.”
S4. “Comprimir el frente del tobillo al frenar o agacharse y recuperar la forma al levantarse. Revisar que costuras, bordes y adornos acompañen el contorno.”
S5. “Ajustar flexibilidad y altura para la zapatilla de Pip, la bota alta de Vela y la bota reforzada de Oro. Conservar rígida la puntera metálica y probar ambos pies.”
S6. “Medir talón y punta visibles respecto del suelo durante cada apoyo previsto: máximo 1 px de error o informar el caso. Probar edición del pie, deshacer, reabrir y confirmar que los proyectos anteriores no cambian.”
S7. “Entregar primeros planos sin efectos a velocidad normal y 3× lenta, más las tres tomas completas con cámara. Verificar los 206 cuadros de cada personaje y conservar los originales de v0.8.”

## Tasks
T1 S1 · visual baseline · done · 6d52dbc · 98 closeups; 1236 samples
T2 S2 · Vela upper · done · 3f91ce0 · 412 cuffs, sole delta 0 px
T3 S3 · flexible sole · done · 1e88c00 · 14022 samples; 8221 flat supports; 0.1508 px contact error
T4 S4 · folds · done · e428ac5 · 7462 samples; 6 px compression; sole unchanged
T5 S5 · materials · done · fe872a7 · six projects; 15060 foot samples, rigid cap
T6 S6 · contact and editor verification · done · ae86f52 · 223140 samples, 12 edits, 6 reopens, 1854 legacy frames
T7 S7 · comparison and full takes · done · docs(footwear): record final comparisons and editable takes · 3090 frames

## Log
L1. “se aplicaron bien lso efectos, lo unico nose si se arreglar ahora o despues el lo de los zapatos cuando doblan el pie para movelos los zapatos en la parte de arriba no se doblan parace como si tuvieran unas cubetas en vez de zapatos, le zalata qeu se adapten al movimeinto, como lo vez se arregla eso o seguimos”
L2. “hazme el plan para arreglar ese problema”
L3. trazempo-v081 v2 · [{"op":"run","mode":"all","item":"baseline"}]

L4. T7 evidence: exports/trazempo-v081/{metrics.json,crops.csv,preview.jpg}; six editable copies matched, nine videos verified.

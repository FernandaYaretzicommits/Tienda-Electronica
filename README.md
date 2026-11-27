# ⚡ Tienda Electrónica en Solana

Punto de venta para una tienda de electrónicos que cobra en **SOL**, con un programa on-chain para registrar ventas, inventario, garantías y devoluciones.

## Contenido

- `index.html`: el punto de venta (catálogo, carrito, conversión de pesos a SOL, cobro con QR de Solana Pay e historial). Funciona solo, sin instalar nada.
- `programa/lib.rs`: el programa de Solana (Anchor) para registrar todo on-chain.

## Ver la página en línea (GitHub Pages)

1. En el repositorio entra a **Settings → Pages**.
2. En **Branch** elige `main` y la carpeta `/ (root)`, y presiona **Save**.
3. En un minuto tendrás el enlace: `https://TU_USUARIO.github.io/NOMBRE_DEL_REPO/`

En la página:
1. Pega la dirección de tu wallet (Phantom o Solflare).
2. Presiona ↻ para traer el precio actual del SOL, o escríbelo a mano.
3. Toca productos para armar el carrito y presiona **Cobrar**.
4. El cliente escanea el QR; cuando recibas el pago, toca **Pago recibido ✓**.

> Para pruebas usa la red **devnet** en tu wallet (SOL gratis, sin valor real).

## Publicar el programa (Solana Playground)

1. Entra a <https://beta.solpg.io> y crea un proyecto nuevo con **Anchor (Rust)**.
2. Reemplaza el contenido de `src/lib.rs` con el de `programa/lib.rs`.
3. Crea una wallet de prueba, cambia a **devnet** y pide SOL con `solana airdrop 2`.
4. Presiona **Build** y luego **Deploy**.
5. Copia el **Program ID** resultante y pégalo en `declare_id!(...)` si el Playground no lo hizo solo.

### Instrucciones del programa

| Instrucción | Quién la firma | Descripción |
|---|---|---|
| `initialize_store(name)` | Dueño | Crea la tienda |
| `add_product(sku, name, category, price, stock, warranty_months)` | Dueño | Agrega un producto |
| `update_product(price?, warranty_months?, active?)` | Dueño | Edita un producto |
| `restock(amount)` | Dueño | Suma inventario |
| `make_sale(quantity)` | Cliente | Compra y paga en SOL |
| `refund_sale()` | Dueño | Reembolsa una venta (máx. 7 días) |

Eventos: `SaleMade`, `LowStock` (3 unidades o menos) y `SaleRefunded`.

## Seguridad

Nunca subas a GitHub tu frase semilla, tu clave privada ni archivos como `id.json`.

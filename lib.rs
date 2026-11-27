use anchor_lang::prelude::*;
use anchor_lang::system_program::{transfer, Transfer};

// Reemplaza con tu ID real: `anchor keys sync`
declare_id!("Fg6PaFpoGXkYsidMpWTK6W2BeZ7FEfcYkg476zPFsLnS");

const RETURN_WINDOW_SECS: i64 = 7 * 24 * 60 * 60; // 7 días para devoluciones
const SECS_PER_MONTH: i64 = 30 * 24 * 60 * 60;
const LOW_STOCK: u64 = 3;

#[program]
pub mod tienda_electronica {
    use super::*;

    /// Crea la tienda (una por dueño).
    pub fn initialize_store(ctx: Context<InitializeStore>, name: String) -> Result<()> {
        require!(name.len() <= 32, ShopError::TextTooLong);
        let store = &mut ctx.accounts.store;
        store.owner = ctx.accounts.owner.key();
        store.name = name;
        store.product_count = 0;
        store.sale_count = 0;
        store.total_revenue = 0;
        store.bump = ctx.bumps.store;
        Ok(())
    }

    /// Agrega un producto electrónico al catálogo (precio en lamports).
    pub fn add_product(
        ctx: Context<AddProduct>,
        sku: String,
        name: String,
        category: Category,
        price: u64,
        stock: u64,
        warranty_months: u8,
    ) -> Result<()> {
        require!(sku.len() <= 16 && name.len() <= 32, ShopError::TextTooLong);
        require!(price > 0, ShopError::InvalidPrice);

        let store = &mut ctx.accounts.store;
        let product = &mut ctx.accounts.product;
        product.store = store.key();
        product.id = store.product_count;
        product.sku = sku;
        product.name = name;
        product.category = category;
        product.price = price;
        product.stock = stock;
        product.warranty_months = warranty_months;
        product.active = true;
        product.bump = ctx.bumps.product;

        store.product_count = store
            .product_count
            .checked_add(1)
            .ok_or(ShopError::MathOverflow)?;
        Ok(())
    }

    /// Cambia precio, garantía y/o disponibilidad.
    pub fn update_product(
        ctx: Context<UpdateProduct>,
        price: Option<u64>,
        warranty_months: Option<u8>,
        active: Option<bool>,
    ) -> Result<()> {
        let product = &mut ctx.accounts.product;
        if let Some(p) = price {
            require!(p > 0, ShopError::InvalidPrice);
            product.price = p;
        }
        if let Some(w) = warranty_months {
            product.warranty_months = w;
        }
        if let Some(a) = active {
            product.active = a;
        }
        Ok(())
    }

    /// Suma inventario.
    pub fn restock(ctx: Context<UpdateProduct>, amount: u64) -> Result<()> {
        let product = &mut ctx.accounts.product;
        product.stock = product
            .stock
            .checked_add(amount)
            .ok_or(ShopError::MathOverflow)?;
        Ok(())
    }

    /// Venta: el cliente paga en SOL al dueño, baja el stock y se guarda
    /// un recibo on-chain con la fecha en que vence la garantía.
    pub fn make_sale(ctx: Context<MakeSale>, quantity: u32) -> Result<()> {
        require!(quantity > 0, ShopError::InvalidQuantity);

        let product = &mut ctx.accounts.product;
        require!(product.active, ShopError::ProductInactive);
        require!(product.stock >= quantity as u64, ShopError::InsufficientStock);

        let total = product
            .price
            .checked_mul(quantity as u64)
            .ok_or(ShopError::MathOverflow)?;

        transfer(
            CpiContext::new(
                ctx.accounts.system_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.buyer.to_account_info(),
                    to: ctx.accounts.owner.to_account_info(),
                },
            ),
            total,
        )?;

        product.stock -= quantity as u64;
        let now = Clock::get()?.unix_timestamp;

        let store = &mut ctx.accounts.store;
        let sale = &mut ctx.accounts.sale;
        sale.store = store.key();
        sale.id = store.sale_count;
        sale.buyer = ctx.accounts.buyer.key();
        sale.product = product.key();
        sale.quantity = quantity;
        sale.total = total;
        sale.timestamp = now;
        sale.warranty_expires = now + (product.warranty_months as i64) * SECS_PER_MONTH;
        sale.refunded = false;
        sale.bump = ctx.bumps.sale;

        store.sale_count = store
            .sale_count
            .checked_add(1)
            .ok_or(ShopError::MathOverflow)?;
        store.total_revenue = store
            .total_revenue
            .checked_add(total)
            .ok_or(ShopError::MathOverflow)?;

        emit!(SaleMade {
            store: store.key(),
            sale_id: sale.id,
            buyer: sale.buyer,
            product: sale.product,
            quantity,
            total,
        });

        if product.stock <= LOW_STOCK {
            emit!(LowStock {
                product: product.key(),
                sku: product.sku.clone(),
                stock: product.stock,
            });
        }
        Ok(())
    }

    /// Devolución: el dueño reembolsa dentro de 7 días, el stock regresa
    /// al inventario y los ingresos se descuentan.
    pub fn refund_sale(ctx: Context<RefundSale>) -> Result<()> {
        let sale = &mut ctx.accounts.sale;
        require!(!sale.refunded, ShopError::AlreadyRefunded);

        let now = Clock::get()?.unix_timestamp;
        require!(
            now - sale.timestamp <= RETURN_WINDOW_SECS,
            ShopError::ReturnWindowClosed
        );

        transfer(
            CpiContext::new(
                ctx.accounts.system_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.owner.to_account_info(),
                    to: ctx.accounts.buyer.to_account_info(),
                },
            ),
            sale.total,
        )?;

        let product = &mut ctx.accounts.product;
        product.stock = product
            .stock
            .checked_add(sale.quantity as u64)
            .ok_or(ShopError::MathOverflow)?;

        let store = &mut ctx.accounts.store;
        store.total_revenue = store.total_revenue.saturating_sub(sale.total);
        sale.refunded = true;

        emit!(SaleRefunded {
            store: store.key(),
            sale_id: sale.id,
            total: sale.total,
        });
        Ok(())
    }
}

// ───────────────────────── Cuentas ─────────────────────────

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, InitSpace)]
pub enum Category {
    Celulares,
    Audio,
    Computo,
    Accesorios,
    Wearables,
    Otros,
}

#[account]
#[derive(InitSpace)]
pub struct Store {
    pub owner: Pubkey,
    #[max_len(32)]
    pub name: String,
    pub product_count: u64,
    pub sale_count: u64,
    pub total_revenue: u64, // lamports
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct Product {
    pub store: Pubkey,
    pub id: u64,
    #[max_len(16)]
    pub sku: String,
    #[max_len(32)]
    pub name: String,
    pub category: Category,
    pub price: u64, // lamports por unidad
    pub stock: u64,
    pub warranty_months: u8,
    pub active: bool,
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct Sale {
    pub store: Pubkey,
    pub id: u64,
    pub buyer: Pubkey,
    pub product: Pubkey,
    pub quantity: u32,
    pub total: u64,
    pub timestamp: i64,
    pub warranty_expires: i64,
    pub refunded: bool,
    pub bump: u8,
}

// ─────────────────────── Contextos ────────────────────────

#[derive(Accounts)]
pub struct InitializeStore<'info> {
    #[account(
        init,
        payer = owner,
        space = 8 + Store::INIT_SPACE,
        seeds = [b"store", owner.key().as_ref()],
        bump
    )]
    pub store: Account<'info, Store>,
    #[account(mut)]
    pub owner: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct AddProduct<'info> {
    #[account(
        mut,
        seeds = [b"store", owner.key().as_ref()],
        bump = store.bump,
        has_one = owner
    )]
    pub store: Account<'info, Store>,
    #[account(
        init,
        payer = owner,
        space = 8 + Product::INIT_SPACE,
        seeds = [b"product", store.key().as_ref(), &store.product_count.to_le_bytes()],
        bump
    )]
    pub product: Account<'info, Product>,
    #[account(mut)]
    pub owner: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct UpdateProduct<'info> {
    #[account(
        seeds = [b"store", owner.key().as_ref()],
        bump = store.bump,
        has_one = owner
    )]
    pub store: Account<'info, Store>,
    #[account(
        mut,
        seeds = [b"product", store.key().as_ref(), &product.id.to_le_bytes()],
        bump = product.bump,
        has_one = store
    )]
    pub product: Account<'info, Product>,
    pub owner: Signer<'info>,
}

#[derive(Accounts)]
pub struct MakeSale<'info> {
    #[account(
        mut,
        seeds = [b"store", store.owner.as_ref()],
        bump = store.bump
    )]
    pub store: Account<'info, Store>,
    #[account(
        mut,
        seeds = [b"product", store.key().as_ref(), &product.id.to_le_bytes()],
        bump = product.bump,
        has_one = store
    )]
    pub product: Account<'info, Product>,
    #[account(
        init,
        payer = buyer,
        space = 8 + Sale::INIT_SPACE,
        seeds = [b"sale", store.key().as_ref(), &store.sale_count.to_le_bytes()],
        bump
    )]
    pub sale: Account<'info, Sale>,
    #[account(mut)]
    pub buyer: Signer<'info>,
    /// CHECK: se valida contra store.owner
    #[account(mut, address = store.owner)]
    pub owner: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct RefundSale<'info> {
    #[account(
        mut,
        seeds = [b"store", owner.key().as_ref()],
        bump = store.bump,
        has_one = owner
    )]
    pub store: Account<'info, Store>,
    #[account(
        mut,
        address = sale.product,
        has_one = store
    )]
    pub product: Account<'info, Product>,
    #[account(
        mut,
        seeds = [b"sale", store.key().as_ref(), &sale.id.to_le_bytes()],
        bump = sale.bump,
        has_one = store
    )]
    pub sale: Account<'info, Sale>,
    #[account(mut)]
    pub owner: Signer<'info>,
    /// CHECK: se valida contra sale.buyer
    #[account(mut, address = sale.buyer)]
    pub buyer: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

// ───────────────────── Eventos y errores ──────────────────

#[event]
pub struct SaleMade {
    pub store: Pubkey,
    pub sale_id: u64,
    pub buyer: Pubkey,
    pub product: Pubkey,
    pub quantity: u32,
    pub total: u64,
}

#[event]
pub struct LowStock {
    pub product: Pubkey,
    pub sku: String,
    pub stock: u64,
}

#[event]
pub struct SaleRefunded {
    pub store: Pubkey,
    pub sale_id: u64,
    pub total: u64,
}

#[error_code]
pub enum ShopError {
    #[msg("Texto demasiado largo (SKU máx. 16, nombre máx. 32)")]
    TextTooLong,
    #[msg("Precio inválido")]
    InvalidPrice,
    #[msg("Cantidad inválida")]
    InvalidQuantity,
    #[msg("Producto inactivo")]
    ProductInactive,
    #[msg("Stock insuficiente")]
    InsufficientStock,
    #[msg("La venta ya fue reembolsada")]
    AlreadyRefunded,
    #[msg("El plazo de devolución (7 días) ya venció")]
    ReturnWindowClosed,
    #[msg("Desbordamiento aritmético")]
    MathOverflow,
}

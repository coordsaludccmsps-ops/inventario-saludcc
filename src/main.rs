use actix_files::Files;
use actix_web::{web, App, HttpServer, Responder, HttpResponse};
use serde::{Serialize, Deserialize};
use std::sync::Mutex;
use std::fs::File;
use std::io::{BufReader, BufWriter};
use chrono::{Local, Datelike};

#[derive(Serialize, Deserialize, Clone)]
struct Producto {
    codigo: String,
    nombre: String,
    categoria: String,
    descripcion: String,
    cantidad: i32,
}

#[derive(Serialize, Deserialize)]
struct ProductoInput {
    codigo: String,
    nombre: String,
    categoria: String,
    descripcion: String,
    cantidad: i32,
}

#[derive(Serialize, Deserialize)]
struct AjusteStock {
    codigo: String,
    cantidad: i32,
    usuario: String,
}

#[derive(Serialize, Deserialize, Clone)]
struct Movimiento {
    fecha: String,
    codigo: String,
    nombre: String,
    cambio: i32,
    usuario: String,
}

#[derive(Serialize, Deserialize)]
struct FiltroReporte {
    mes: u32,
    anio: i32,
}

struct AppState {
    inventario: Mutex<Vec<Producto>>,
}

/* ================= INVENTARIO ================= */

fn cargar_inventario() -> Vec<Producto> {
    if let Ok(file) = File::open("inventario.json") {
        let reader = BufReader::new(file);
        if let Ok(data) = serde_json::from_reader(reader) {
            return data;
        }
    }
    Vec::new()
}

fn guardar_inventario(inv: &Vec<Producto>) {
    if let Ok(file) = File::create("inventario.json") {
        let writer = BufWriter::new(file);
        let _ = serde_json::to_writer_pretty(writer, inv);
    }
}

/* ================= MOVIMIENTOS ================= */

fn cargar_movimientos() -> Vec<Movimiento> {
    if let Ok(file) = File::open("movimientos.json") {
        let reader = BufReader::new(file);
        if let Ok(data) = serde_json::from_reader(reader) {
            return data;
        }
    }
    Vec::new()
}

fn guardar_movimientos(movs: &Vec<Movimiento>) {
    if let Ok(file) = File::create("movimientos.json") {
        let writer = BufWriter::new(file);
        let _ = serde_json::to_writer_pretty(writer, movs);
    }
}

/* ================= ENDPOINTS ================= */

async fn agregar_producto(
    info: web::Json<ProductoInput>,
    data: web::Data<AppState>,
) -> impl Responder {
    let mut inv = data.inventario.lock().unwrap();

    if inv.iter().any(|p| p.codigo == info.codigo) {
        return HttpResponse::Ok().body("El código ya existe ❌");
    }

    inv.push(Producto {
        codigo: info.codigo.clone(),
        nombre: info.nombre.clone(),
        categoria: info.categoria.clone(),
        descripcion: info.descripcion.clone(),
        cantidad: info.cantidad,
    });

    guardar_inventario(&inv);
    HttpResponse::Ok().body("Producto agregado correctamente ✔️")
}

async fn ajustar_stock(
    info: web::Json<AjusteStock>,
    data: web::Data<AppState>,
) -> impl Responder {
    let mut inv = data.inventario.lock().unwrap();
    let mut movs = cargar_movimientos();

    if let Some(p) = inv.iter_mut().find(|p| p.codigo == info.codigo) {
        p.cantidad += info.cantidad;
        if p.cantidad < 0 {
            p.cantidad = 0;
        }

        movs.push(Movimiento {
            fecha: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            codigo: p.codigo.clone(),
            nombre: p.nombre.clone(),
            cambio: info.cantidad,
            usuario: info.usuario.clone(),
        });

        guardar_inventario(&inv);
        guardar_movimientos(&movs);

        return HttpResponse::Ok().body("Movimiento registrado ✔️");
    }

    HttpResponse::Ok().body("Producto no encontrado ❌")
}

async fn obtener_inventario(data: web::Data<AppState>) -> impl Responder {
    let inv = data.inventario.lock().unwrap();
    HttpResponse::Ok().json(&*inv)
}

/* ===== REPORTE MENSUAL ===== */

async fn reporte_mensual(info: web::Json<FiltroReporte>) -> impl Responder {
    let movs = cargar_movimientos();
    let mut csv = String::from("Fecha,Código,Nombre,Cambio,Usuario\n");

    for m in movs {
        if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(&m.fecha, "%Y-%m-%d %H:%M:%S") {
            if dt.month() == info.mes && dt.year() == info.anio {
                csv.push_str(&format!(
                    "{},{},{},{},{}\n",
                    m.fecha, m.codigo, m.nombre, m.cambio, m.usuario
                ));
            }
        }
    }

    HttpResponse::Ok()
        .append_header(("Content-Type", "text/csv"))
        .append_header((
            "Content-Disposition",
            "attachment; filename=reporte_mensual.csv",
        ))
        .body(csv)
}

/* ================= MAIN ================= */

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let data = web::Data::new(AppState {
        inventario: Mutex::new(cargar_inventario()),
    });

    println!("🚀 Servidor iniciado en http://localhost:8080");

    HttpServer::new(move || {
        App::new()
            .app_data(data.clone())
            .service(web::resource("/api/agregar").route(web::post().to(agregar_producto)))
            .service(web::resource("/api/ajustar").route(web::post().to(ajustar_stock)))
            .service(web::resource("/api/inventario").route(web::get().to(obtener_inventario)))
            .service(web::resource("/api/reporte_mensual").route(web::post().to(reporte_mensual)))
            .service(Files::new("/", "./static").index_file("index.html"))
    })
    .bind(("0.0.0.0", 8080))?
    .run()
    .await
}

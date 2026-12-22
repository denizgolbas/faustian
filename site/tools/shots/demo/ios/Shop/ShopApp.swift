// "Shop": the tiny demo app the website's simulator screen and video show. A product list, a cart
// badge and one button per product; no network, no accounts, nothing stored.
import SwiftUI

struct Product: Identifiable {
    let id: Int
    let name: String
    let detail: String
    let price: Double
    let symbol: String
    let tint: Color
}

let products = [
    Product(id: 1, name: "Espresso beans", detail: "250 g · dark roast", price: 9.90, symbol: "cup.and.saucer.fill", tint: .brown),
    Product(id: 2, name: "Pour-over kettle", detail: "0.9 l · steel", price: 42.00, symbol: "drop.fill", tint: .blue),
    Product(id: 3, name: "Paper filters", detail: "100 pieces", price: 4.50, symbol: "doc.fill", tint: .orange),
    Product(id: 4, name: "Hand grinder", detail: "Ceramic burr", price: 58.00, symbol: "gearshape.fill", tint: .green),
    Product(id: 5, name: "Glass server", detail: "600 ml", price: 21.00, symbol: "wineglass.fill", tint: .purple),
]

@main
struct ShopApp: App {
    var body: some Scene {
        WindowGroup { ShopView() }
    }
}

struct ShopView: View {
    @State private var cart: [Int: Int] = [:]

    var count: Int { cart.values.reduce(0, +) }
    var total: Double { products.reduce(0) { $0 + Double(cart[$1.id] ?? 0) * $1.price } }

    var body: some View {
        NavigationStack {
            List(products) { product in
                HStack(spacing: 14) {
                    Image(systemName: product.symbol)
                        .font(.title3)
                        .foregroundStyle(.white)
                        .frame(width: 46, height: 46)
                        .background(product.tint.gradient, in: RoundedRectangle(cornerRadius: 12))
                    VStack(alignment: .leading, spacing: 2) {
                        Text(product.name).font(.headline)
                        Text(product.detail).font(.subheadline).foregroundStyle(.secondary)
                        Text(product.price, format: .currency(code: "EUR")).font(.subheadline.weight(.semibold))
                    }
                    Spacer()
                    Button {
                        withAnimation(.snappy) { cart[product.id, default: 0] += 1 }
                    } label: {
                        Text((cart[product.id] ?? 0) > 0 ? "Added · \(cart[product.id] ?? 0)" : "Add")
                            .font(.subheadline.weight(.semibold))
                            .padding(.horizontal, 6)
                    }
                    .buttonStyle(.borderedProminent)
                    .tint((cart[product.id] ?? 0) > 0 ? .green : .orange)
                    .accessibilityIdentifier("add-\(product.id)")
                }
                .padding(.vertical, 4)
            }
            .navigationTitle("Shop")
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Label("\(count)", systemImage: count > 0 ? "cart.fill" : "cart")
                        .labelStyle(.titleAndIcon)
                        .font(.headline)
                        .accessibilityIdentifier("cart")
                }
            }
            .safeAreaInset(edge: .bottom) {
                if count > 0 {
                    Text("\(count) in the cart · \(total.formatted(.currency(code: "EUR")))")
                        .font(.headline)
                        .frame(maxWidth: .infinity)
                        .padding()
                        .background(.orange.gradient, in: RoundedRectangle(cornerRadius: 16))
                        .foregroundStyle(.white)
                        .padding(.horizontal)
                        .transition(.move(edge: .bottom).combined(with: .opacity))
                }
            }
        }
        .environment(\.locale, Locale(identifier: "en_IE"))
    }
}

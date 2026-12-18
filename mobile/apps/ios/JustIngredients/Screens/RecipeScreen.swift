import App
import SwiftUI

struct RecipeScreen: View {
    let view: RecipeView
    let send: (Event) -> Void
    @State private var scale: String
    @FocusState private var scaleFocused: Bool

    init(view: RecipeView, send: @escaping (Event) -> Void) {
        self.view = view
        self.send = send
        _scale = State(initialValue: view.scaleInput)
    }

    var body: some View {
        List {
            if let banner = view.banner {
                Banner(text: banner).listRowInsets(EdgeInsets())
            }
            if view.gone {
                Button("Back") { send(.leaveRecipe) }
                    .frame(maxWidth: .infinity)
            } else {
                content
            }
        }
        .listStyle(.insetGrouped)
        .navigationTitle(view.title)
        .navigationBarTitleDisplayMode(.inline)
    }

    @ViewBuilder private var content: some View {
        if let memo = view.memo {
            Section { Text(memo) }
        }
        Section {
            Picker("Units", selection: Binding(get: { view.units }, set: { send(.setUnits($0)) })) {
                ForEach(unitLabels, id: \.0) { units, label in
                    Text(label).tag(units)
                }
            }
            .pickerStyle(.segmented)
            .listRowInsets(EdgeInsets(top: 8, leading: 16, bottom: 8, trailing: 16))
            VStack(alignment: .leading, spacing: 4) {
                // The label names the field for VoiceOver (the prompt alone is not a name).
                LabeledContent("Scale") {
                    TextField("Scale", text: $scale, prompt: Text("x2, 4 eggs, d24 -> d28"))
                        .focused($scaleFocused)
                        .submitLabel(.done)
                        .autocorrectionDisabled()
                        .textInputAutocapitalization(.never)
                        .multilineTextAlignment(.trailing)
                        .onChange(of: scale) { _, scale in send(.setScale(scale)) }
                }
                if let line = view.scaleError ?? view.scaleLine {
                    Text(line)
                        .font(.footnote)
                        .foregroundStyle(view.scaleError == nil ? Color.secondary : Color.red)
                        .onChange(of: line) { _, line in AccessibilityNotification.Announcement(line).post() }
                }
            }
        } header: {
            Text("Units")
        }
        Section {
            if view.loading {
                ProgressView().frame(maxWidth: .infinity).accessibilityLabel("Loading")
            }
            ForEach(Array(view.ingredients.enumerated()), id: \.offset) { _, ingredient in
                IngredientRow(ingredient: ingredient)
            }
        } header: {
            Text("Ingredients").accessibilityAddTraits(.isHeader)
        }
        if !view.linked.isEmpty {
            Section {
                ForEach(view.linked, id: \.id) { linked in
                    Button(linked.name) { send(.openRecipe(linked.id)) }
                }
            } header: {
                Text("Linked recipes").accessibilityAddTraits(.isHeader)
            }
        }
        Section {
            KeepAwakeToggle(on: view.keepAwake, send: send)
        }
    }
}

private struct IngredientRow: View {
    let ingredient: IngredientView

    var body: some View {
        // Measure and name side by side; with large text sizes, one above the other.
        ViewThatFits(in: .horizontal) {
            HStack(alignment: .firstTextBaseline, spacing: 16) {
                measure.frame(minWidth: 96, alignment: .leading)
                Text(ingredient.name).frame(maxWidth: .infinity, alignment: .leading)
            }
            VStack(alignment: .leading, spacing: 2) {
                measure
                Text(ingredient.name)
            }
        }
        // One element for VoiceOver: "250 g, farine, converted".
        .accessibilityElement(children: .combine)
        .accessibilityValue(ingredient.converted ? Text("converted") : Text(verbatim: ""))
    }

    private var measure: some View {
        // A converted measure is in italics (the view did not save it like that).
        Text(ingredient.measure).italic(ingredient.converted)
    }
}
